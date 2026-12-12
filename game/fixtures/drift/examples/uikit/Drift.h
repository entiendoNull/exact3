#ifndef DRIFT_PREVIEW_H
#define DRIFT_PREVIEW_H
#include <stdint.h>

/* Calls draw synchronously with each published sprite at tick zero. */
void drift_preview(void *context, void (*draw)(void *, float x, float y, uint16_t cell));
#endif
