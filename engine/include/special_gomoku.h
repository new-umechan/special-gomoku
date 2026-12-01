#ifndef SPECIAL_GOMOKU_H
#define SPECIAL_GOMOKU_H
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define SG_BOARD_WORDS 617
#define SG_MOVE_WORDS 5

typedef struct SgGame SgGame;
typedef struct SgBatch SgBatch;

uint32_t sg_rules_version(void);
/* Input is a NUL-terminated UTF-8 JSON string. Invalid input returns NULL. */
SgGame *sg_new(const char *input, uint32_t seed);
SgGame *sg_clone(const SgGame *game);
void sg_free(SgGame *game);

/* Return the required capacity in int16_t elements. A NULL or short buffer is never written. */
size_t sg_board(const SgGame *game, int16_t *output, size_t capacity);
size_t sg_legal_moves(const SgGame *game, int16_t *output, size_t capacity);
/* Accept a public observation as JSON. Return SIZE_MAX for invalid JSON. */
size_t sg_observation_legal_moves(const char *input, int16_t *output, size_t capacity);
/* Provide five action words. Return -1 for illegal actions or the outcome code. */
int16_t sg_step(SgGame *game, const int16_t *action);
/* Seeds and output each contain count elements and must not overlap. */
size_t sg_rollouts(const SgGame *game, const uint32_t *seeds, size_t count,
    uint16_t max_steps, int16_t *output);

SgBatch *sg_batch_new(void);
void sg_batch_free(SgBatch *batch);
bool sg_batch_push(SgBatch *batch, const SgGame *game);
size_t sg_batch_boards(const SgBatch *batch, int16_t *output, size_t capacity);
/* Provide count * SG_MOVE_WORDS action words and count output words in distinct buffers. */
bool sg_batch_step(SgBatch *batch, const int16_t *actions, size_t count, int16_t *output);

/* Handles must be live and uniquely borrowed for mutation. Free each owned handle once. */
#ifdef __cplusplus
}
#endif
#endif
