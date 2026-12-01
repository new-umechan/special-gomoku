use crate::{
    add, coords, get, inside, offset, set, Ability, Board, Color, Coord, Event, Game, Move, Stage,
    Stone, SIZE,
};

pub(crate) const DIRS4: [Coord; 4] = [[0, -1], [1, 0], [0, 1], [-1, 0]];
pub(crate) const LINE_DIRS: [Coord; 4] = [[1, 0], [0, 1], [1, 1], [1, -1]];
const DIRS8: [Coord; 8] = [
    [-1, -1],
    [0, -1],
    [1, -1],
    [-1, 0],
    [1, 0],
    [-1, 1],
    [0, 1],
    [1, 1],
];
const RING: [Coord; 8] = [
    [-1, -1],
    [0, -1],
    [1, -1],
    [1, 0],
    [1, 1],
    [0, 1],
    [-1, 1],
    [-1, 0],
];
const FUSE: i16 = 2;

pub(crate) struct Resolution {
    pub(crate) before: Option<Board>,
    pub(crate) steps: Vec<Stage>,
    pub(crate) last_move: Option<Coord>,
}

pub(crate) struct Effects<'a> {
    game: &'a mut Game,
    record: bool,
    current: Vec<Event>,
    steps: Vec<Stage>,
    changed: bool,
    placed: Vec<Coord>,
    track_placements: bool,
    primary: u32,
}

impl<'a> Effects<'a> {
    pub(crate) fn new(game: &'a mut Game, record: bool) -> Self {
        Self {
            game,
            record,
            current: Vec::new(),
            steps: Vec::new(),
            changed: false,
            placed: Vec::new(),
            track_placements: false,
            primary: 0,
        }
    }

    pub(crate) fn resolve(mut self, action: Move, color: Color, ability: Ability) -> Resolution {
        let at = [action.x, action.y];
        let owner = (ability == Ability::Spy).then_some(color);
        let stone_color = if owner.is_some() {
            color.other()
        } else {
            color
        };
        let primary = self.place(at, Some(stone_color), ability, owner);
        self.primary = primary;
        let before = self.record.then(|| *self.board());
        self.track_placements = true;
        self.on_place(at, color, ability, action.target);
        self.stage();
        self.grow(color);
        self.stage();
        self.fuse_tick(Some(primary));
        self.stage();

        // Mine checks follow the newly placed stones by identity after gravity settles.
        let mut new_uids = vec![primary];
        new_uids.extend(
            self.placed
                .iter()
                .filter_map(|&p| self.at(p).map(|s| s.uid)),
        );
        self.track_placements = false;
        for round in 0..12 {
            self.settle();
            if round == 0 {
                for &uid in &new_uids {
                    self.mine_check(uid);
                }
            }
            self.go_traps();
            if !self.changed {
                break;
            }
            self.stage();
        }
        Resolution {
            last_move: self.find(primary),
            before,
            steps: self.steps,
        }
    }

    fn board(&self) -> &Board {
        &self.game.position.board
    }

    fn at(&self, at: Coord) -> Option<Stone> {
        get(self.board(), at)
    }

    fn put(&mut self, at: Coord, stone: Option<Stone>) {
        set(&mut self.game.position.board, at, stone);
    }

    fn event(
        &mut self,
        kind: &'static str,
        [x, y]: Coord,
        from: Option<Coord>,
        color: Option<Color>,
        by: Option<Ability>,
    ) {
        self.changed = true;
        if self.record {
            self.current.push(Event {
                kind,
                x,
                y,
                from_x: from.map(|p| p[0]),
                from_y: from.map(|p| p[1]),
                color,
                by,
            });
        }
    }

    fn stage(&mut self) {
        if self.changed && self.record {
            self.steps.push(Stage {
                last_move: self.find(self.primary),
                board: *self.board(),
                fx: std::mem::take(&mut self.current),
            });
        }
        self.changed = false;
    }

    fn place(
        &mut self,
        at: Coord,
        color: Option<Color>,
        ability: Ability,
        owner: Option<Color>,
    ) -> u32 {
        self.game.next_uid += 1;
        let uid = self.game.next_uid;
        self.put(
            at,
            Some(Stone {
                color,
                ability,
                owner,
                age: None,
                fuse: (ability == Ability::TimeBomb).then_some(FUSE),
                placed_at: self.game.position.move_count,
                uid,
            }),
        );
        self.event("placed", at, None, None, None);
        if self.track_placements {
            self.placed.push(at);
        }
        uid
    }

    fn remove(&mut self, at: Coord, by: Option<Ability>, from: Option<Coord>) -> bool {
        let Some(stone) = self.at(at).filter(|s| s.ability != Ability::Shield) else {
            return false;
        };
        self.put(at, None);
        self.event("gone", at, from, stone.color, by);
        true
    }

    fn relocate(&mut self, from: Coord, to: Coord) {
        self.put(to, self.at(from));
        self.put(from, None);
        self.event("moved", to, Some(from), None, None);
    }

    fn fixed(&self, at: Coord) -> bool {
        self.at(at).is_some_and(|s| s.ability == Ability::Weight)
    }

    fn on_place(&mut self, at: Coord, color: Color, ability: Ability, target: Option<Coord>) {
        use Ability::*;
        match ability {
            Push => self.push(at),
            Suck => self.suck(at),
            Bomb | Nuke => self.explode(at, if ability == Bomb { 1 } else { 2 }),
            RowBomb => self.line_bomb(at, &[[1, 0]]),
            ColBomb => self.line_bomb(at, &[[0, 1]]),
            DiagBomb => self.line_bomb(at, &[[1, 1], [1, -1]]),
            Othello => self.othello(at, color),
            Spin | SpinBack => self.spin(at, if ability == Spin { 1 } else { -1 }),
            Cataclysm => self.rotate_board(),
            FlipAround => self.flip(DIRS8.map(|dir| add(at, dir))),
            Revolution => self.flip(coords()),
            FastForward => {
                self.fuse_tick(None);
                self.fuse_tick(None);
                self.grow(Color::Black);
                self.grow(Color::White);
            }
            Warp => self.warp(at),
            Sniper => {
                if let Some(target) = target {
                    self.remove(target, Some(Sniper), None);
                }
            }
            Clone | CloneH | CloneV => {
                let [x, y] = at;
                let edge = SIZE as i16 - 1;
                let twin = [
                    if ability == CloneV { x } else { edge - x },
                    if ability == CloneH { y } else { edge - y },
                ];
                if self.at(twin).is_none() {
                    self.place(twin, Some(color), Plain, None);
                }
            }
            Wall => {
                for dir in DIRS4 {
                    let to = add(at, dir);
                    if inside(to) && self.at(to).is_none() {
                        self.place(to, None, Block, None);
                    }
                }
            }
            Jam => {
                for dir in DIRS8 {
                    let to = add(at, dir);
                    if let Some(mut s) = self
                        .at(to)
                        .filter(|s| s.color.is_some() && s.ability != Plain)
                    {
                        s.ability = Plain;
                        s.owner = None;
                        self.put(to, Some(s));
                        self.event("neutralized", to, None, None, None);
                    }
                }
            }
            _ => {}
        }
    }

    fn push(&mut self, at: Coord) {
        for dir in DIRS8 {
            let near = add(at, dir);
            if self.at(near).is_none() || self.fixed(near) {
                continue;
            }
            let far = offset(at, dir, 2);
            if !inside(far) {
                self.remove(near, None, None);
            } else if self.at(far).is_none() {
                self.relocate(near, far);
            }
        }
    }

    fn suck(&mut self, at: Coord) {
        for dir in DIRS8 {
            let near = add(at, dir);
            let far = offset(at, dir, 2);
            if self.at(far).is_some() && !self.fixed(far) && self.at(near).is_none() {
                self.relocate(far, near);
            }
        }
    }

    fn explode(&mut self, at: Coord, radius: i16) {
        for dy in -radius..=radius {
            for dx in -radius..=radius {
                if [dx, dy] != [0, 0] {
                    self.remove(add(at, [dx, dy]), None, None);
                }
            }
        }
    }

    fn line_bomb(&mut self, at: Coord, dirs: &[Coord]) {
        for &dir in dirs {
            for distance in [-2, -1, 1, 2] {
                self.remove(offset(at, dir, distance), None, None);
            }
        }
    }

    fn othello(&mut self, at: Coord, color: Color) {
        for dir in DIRS8 {
            let near = add(at, dir);
            let far = offset(at, dir, 2);
            if let Some(mut s) = self.at(near).filter(|s| s.color == Some(color.other())) {
                if self.at(far).is_some_and(|s| s.color == Some(color)) {
                    s.color = Some(color);
                    self.put(near, Some(s));
                    self.event("flipped", near, None, None, None);
                    break;
                }
            }
        }
    }

    fn spin(&mut self, at: Coord, step: isize) {
        let ring: Vec<_> = RING
            .map(|dir| add(at, dir))
            .into_iter()
            .filter(|&p| inside(p) && !self.fixed(p))
            .collect();
        let old: Vec<_> = ring.iter().map(|&p| self.at(p)).collect();
        for (i, &to) in ring.iter().enumerate() {
            let from = (i as isize - step).rem_euclid(ring.len() as isize) as usize;
            self.put(to, old[from]);
            if from != i && old[from].is_some() {
                self.event("moved", to, Some(ring[from]), None, None);
            }
        }
    }

    fn rotate_board(&mut self) {
        let old = *self.board();
        for from in coords() {
            let to = [SIZE as i16 - 1 - from[1], from[0]];
            let stone = get(&old, from);
            self.put(to, stone);
            if from != to && stone.is_some() {
                self.event("moved", to, Some(from), None, None);
            }
        }
    }

    fn flip(&mut self, cells: impl IntoIterator<Item = Coord>) {
        for at in cells {
            if let Some(mut s) = self.at(at).filter(|s| s.color.is_some()) {
                s.color = s.color.map(Color::other);
                if s.ability == Ability::Spy {
                    s.ability = Ability::Plain;
                    s.owner = None;
                }
                self.put(at, Some(s));
                self.event("flipped", at, None, None, None);
            }
        }
    }

    fn warp(&mut self, at: Coord) {
        let mut moving = Vec::new();
        let edge = SIZE as i16 - 1;
        for dy in -1..=1 {
            for dx in -1..=1 {
                let from = add(at, [dx, dy]);
                if let Some(s) = self.at(from).filter(|s| s.ability != Ability::Weight) {
                    moving.push((from, [edge - from[0], edge - from[1]], s));
                }
            }
        }
        let go: Vec<_> = moving
            .iter()
            .copied()
            .filter(|&(_, to, _)| {
                self.at(to).is_none_or(|s| s.ability != Ability::Shield)
                    || moving.iter().any(|&(from, _, _)| from == to)
            })
            .collect();
        for &(from, _, _) in &go {
            self.put(from, None);
        }
        for (from, to, stone) in go {
            if let Some(old) = self.at(to) {
                self.event("gone", to, None, old.color, None);
            }
            self.put(to, Some(stone));
            self.event("moved", to, Some(from), None, None);
        }
    }

    fn fuse_tick(&mut self, skip: Option<u32>) {
        let lit: Vec<_> = coords()
            .filter_map(|at| {
                self.at(at)
                    .filter(|s| s.ability == Ability::TimeBomb && Some(s.uid) != skip)
                    .map(|s| (at, s.uid))
            })
            .collect();
        for (at, uid) in lit {
            let Some(mut s) = self.at(at).filter(|s| s.uid == uid) else {
                continue;
            };
            let fuse = s.fuse.unwrap_or(FUSE).saturating_sub(1);
            s.fuse = Some(fuse);
            self.put(at, Some(s));
            if fuse <= 0 {
                self.event("boom", at, None, None, None);
                for dir in DIRS8 {
                    self.remove(add(at, dir), Some(Ability::TimeBomb), None);
                }
                self.remove(at, Some(Ability::TimeBomb), None);
            }
        }
    }

    fn grow(&mut self, color: Color) {
        for [x, y] in coords() {
            let at = [x, y];
            let Some(mut stone) = self
                .at(at)
                .filter(|s| s.ability == Ability::Grow && s.color == Some(color))
            else {
                continue;
            };
            let age = stone.age.unwrap_or(0).wrapping_add(1);
            stone.age = Some(age);
            self.put(at, Some(stone));
            if age % 2 != 0 {
                continue;
            }
            let empty: Vec<_> = DIRS4
                .map(|dir| add(at, dir))
                .into_iter()
                .filter(|&p| inside(p) && self.at(p).is_none())
                .collect();
            if !empty.is_empty() {
                let event = (u32::from(self.game.position.move_count) * SIZE as u32 + y as u32)
                    * SIZE as u32
                    + x as u32;
                let to = empty[self.game.random.growth(event, empty.len())];
                self.place(to, Some(color), Ability::Plain, None);
                if let Some(last) = self.current.last_mut() {
                    last.by = Some(Ability::Grow);
                    last.from_x = Some(x);
                    last.from_y = Some(y);
                }
            }
        }
    }

    fn settle(&mut self) {
        let edge = SIZE as i16 - 1;
        for (rows, dy, ability) in [
            ((0..edge).rev().collect::<Vec<_>>(), 1, Ability::Gravity),
            ((1..=edge).collect(), -1, Ability::Antigravity),
        ] {
            for y in rows {
                for x in 0..=edge {
                    let at = [x, y];
                    if self.at(at).is_some_and(|s| s.ability == ability) {
                        self.push_column(at, dy);
                    }
                }
            }
        }
    }

    fn push_column(&mut self, [x, y]: Coord, dy: i16) {
        let mut end = y;
        while self.at([x, end + dy]).is_some() {
            end += dy;
        }
        let against = if dy > 0 {
            Ability::Antigravity
        } else {
            Ability::Gravity
        };
        for n in 0..=(end - y).abs() {
            let at = [x, y + n * dy];
            if self
                .at(at)
                .is_some_and(|s| s.ability == Ability::Weight || s.ability == against)
            {
                return;
            }
        }
        let mut room = 0;
        while inside([x, end + dy * (room + 1)]) && self.at([x, end + dy * (room + 1)]).is_none() {
            room += 1;
        }
        if room > 0 {
            for n in 0..=(end - y).abs() {
                let row = end - n * dy;
                self.relocate([x, row], [x, row + dy * room]);
            }
        }
    }

    fn go_traps(&mut self) {
        for at in coords() {
            let Some(color) = self
                .at(at)
                .filter(|s| s.ability == Ability::Go)
                .and_then(|s| s.color)
            else {
                continue;
            };
            let enemy = color.other();
            for dir in DIRS4 {
                let start = add(at, dir);
                if !self.at(start).is_some_and(|s| s.color == Some(enemy)) {
                    continue;
                }
                let (group, free) = self.group(start, enemy);
                if !free {
                    for p in group {
                        self.remove(p, Some(Ability::Go), None);
                    }
                }
            }
        }
    }

    fn group(&self, start: Coord, color: Color) -> (Vec<Coord>, bool) {
        let mut visited = [[false; SIZE]; SIZE];
        visited[start[1] as usize][start[0] as usize] = true;
        let mut stack = vec![start];
        let mut group = Vec::new();
        let mut free = false;
        while let Some(at) = stack.pop() {
            group.push(at);
            for dir in DIRS4 {
                let [x, y] = add(at, dir);
                if !inside([x, y]) {
                    continue;
                }
                match self.at([x, y]) {
                    None => free = true,
                    Some(s) if s.color == Some(color) && !visited[y as usize][x as usize] => {
                        visited[y as usize][x as usize] = true;
                        stack.push([x, y]);
                    }
                    _ => {}
                }
            }
        }
        (group, free)
    }

    fn mine_check(&mut self, uid: u32) {
        let Some(at) = self.find(uid) else { return };
        let Some(enemy) = self.at(at).and_then(|s| s.color).map(Color::other) else {
            return;
        };
        for dir in DIRS8 {
            let mine = add(at, dir);
            if let Some(mut s) = self
                .at(mine)
                .filter(|s| s.ability == Ability::Mine && s.color == Some(enemy))
            {
                if self.remove(at, Some(Ability::Mine), Some(mine)) {
                    s.ability = Ability::Plain;
                    self.put(mine, Some(s));
                }
                break;
            }
        }
    }

    fn find(&self, uid: u32) -> Option<Coord> {
        coords().find(|&at| self.at(at).is_some_and(|s| s.uid == uid))
    }
}
