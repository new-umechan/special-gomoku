#include "special_gomoku.h"
#include <assert.h>
#include <stdlib.h>
int main(void) {
    const char config[] = "{\"decks\":[{\"plain\":24},{\"plain\":24}]}";
    SgGame *root=sg_new(config,42), *child=sg_clone(root);
    assert(root && child);
    int16_t a[SG_BOARD_WORDS],b[SG_BOARD_WORDS];
    assert(sg_board(root,a,SG_BOARD_WORDS)==SG_BOARD_WORDS);
    size_t len=sg_legal_moves(root,NULL,0);
    assert(len==3*121*5);
    int16_t *moves = (int16_t *)malloc(len * sizeof(*moves));
    assert(moves);
    assert(sg_legal_moves(root,moves,len)==len);
    assert(sg_step(child,moves)==0);
    assert(sg_board(child,b,SG_BOARD_WORDS)==SG_BOARD_WORDS);
    assert(a[0]==-1 && b[0]==0);
    free(moves);
    sg_free(child);sg_free(root);
    return 0;
}
