// reel: every picture the desktop draws, sixty a second by the film's clock, as raw video on stdout.
//
//   reel LOG STOP >raw          until the file STOP is there
//
// It asks the compositor for a copy each time something was drawn (wlr-screencopy, with the pointer), and
// puts it at the sixtieth of a second it was drawn for. Where nothing was drawn the picture before
// stands, as on a real screen. LOG gets a line for each new picture: the film's time in ms, its number, and
// how many sixtieths it stood for. The first line is "size W H". late.py reads it.
#define _GNU_SOURCE
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <time.h>
#include <unistd.h>
#include <wayland-client.h>
#include "sc.h"
static struct wl_shm *shm; static struct wl_output *screen; static struct zwlr_screencopy_manager_v1 *camera;
static struct wl_buffer *buffer; static uint8_t *dots, *held; static uint32_t W, H, S; static int state, turned, swapped;
static void add(void *d, struct wl_registry *r, uint32_t n, const char *i, uint32_t v) {
  if (!strcmp(i, "wl_shm")) shm = wl_registry_bind(r, n, &wl_shm_interface, 1);
  if (!strcmp(i, "wl_output") && !screen) screen = wl_registry_bind(r, n, &wl_output_interface, 1);
  if (!strcmp(i, "zwlr_screencopy_manager_v1")) camera = wl_registry_bind(r, n, &zwlr_screencopy_manager_v1_interface, 2);
}
static void del(void *d, struct wl_registry *r, uint32_t n) {}
static const struct wl_registry_listener R = {add, del};
static int first = 1;
static void size(void *d, struct zwlr_screencopy_frame_v1 *f, uint32_t format, uint32_t w, uint32_t h, uint32_t s) {
  if (!buffer) {
    W = w; H = h; S = s; int fd = memfd_create("reel", 0);
    swapped = format == 0x34324241 || format == 0x34324258; // red first, as GLES has it
    if ((format > 1 && !swapped) || ftruncate(fd, s * h)) { fprintf(stderr, "reel: format %u\n", format); exit(1); }
    dots = mmap(NULL, s * h, PROT_READ, MAP_SHARED, fd, 0); held = malloc(w * h * 4);
    struct wl_shm_pool *p = wl_shm_create_pool(shm, fd, s * h); buffer = wl_shm_pool_create_buffer(p, 0, w, h, s, format);
  }
  if (first) zwlr_screencopy_frame_v1_copy(f, buffer); else zwlr_screencopy_frame_v1_copy_with_damage(f, buffer);
}
static void flags(void *d, struct zwlr_screencopy_frame_v1 *f, uint32_t v) { turned = v & 1; }
static void ready(void *d, struct zwlr_screencopy_frame_v1 *f, uint32_t a, uint32_t b, uint32_t c) { state = 1; }
static void failed(void *d, struct zwlr_screencopy_frame_v1 *f) { state = 2; }
static void damage(void *d, struct zwlr_screencopy_frame_v1 *f, uint32_t x, uint32_t y, uint32_t w, uint32_t h) {}
static const struct zwlr_screencopy_frame_v1_listener F = {.buffer = size, .flags = flags, .ready = ready, .failed = failed, .damage = damage};
static double now(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec * 1000. + t.tv_nsec / 1e6; }
static void put(int64_t n) { while (n-- > 0) if (fwrite(held, 4, W * H, stdout) != W * H) exit(1); }
int main(int argc, char **argv) {
  if (argc < 3) return 2;
  FILE *log = fopen(argv[1], "w"); struct wl_display *w = wl_display_connect(NULL);
  if (!log || !w) return 1;
  wl_registry_add_listener(wl_display_get_registry(w), &R, NULL); wl_display_roundtrip(w);
  if (!shm || !screen || !camera) { fprintf(stderr, "reel: no screencopy\n"); return 1; }
  int64_t at = 0, count = 0; double beat = 0; setvbuf(stdout, NULL, _IOFBF, 1 << 20);
  while (access(argv[2], F_OK)) {
    struct zwlr_screencopy_frame_v1 *f = zwlr_screencopy_manager_v1_capture_output(camera, 1, screen);
    zwlr_screencopy_frame_v1_add_listener(f, &F, NULL); state = 0;
    while (!state && access(argv[2], F_OK)) {
      wl_display_flush(w);
      struct pollfd { int fd; short e, r; } p = {wl_display_get_fd(w), 1, 0}; extern int poll(struct pollfd *, unsigned long, int);
      if (wl_display_prepare_read(w)) { wl_display_dispatch_pending(w); continue; }
      if (poll(&p, 1, 5) > 0) wl_display_read_events(w); else wl_display_cancel_read(w);
      wl_display_dispatch_pending(w);
    }
    if (state == 1) {
      // The compositor has a beat of its own, sixty a second, and a picture is there some time after it, now
      // sooner, now later. So the beat is found from the pictures, and each is put at the nearest one: cut at a
      // fixed edge, two would fall into one sixtieth and none into the next.
      double ms = now(), t = ms * 60 / 1000; if (first) beat = t - (int64_t)t;
      int64_t n = (int64_t)(t - beat + .5); beat += .05 * (t - beat - n);
      if (first) { fprintf(log, "size %u %u\n", W, H); at = n; } else put(n - at);
      fprintf(log, "%.2f %lld %lld\n", ms, (long long)n, (long long)(n - at)); fflush(log);
      for (uint32_t y = 0; y < H; y++) {
        const uint8_t *from = dots + (turned ? H - 1 - y : y) * S; uint8_t *to = held + y * W * 4;
        if (!swapped) memcpy(to, from, W * 4);
        else for (uint32_t x = 0; x < W * 4; x += 4) { to[x] = from[x + 2]; to[x + 1] = from[x + 1]; to[x + 2] = from[x]; to[x + 3] = 255; }
      }
      at = n; first = 0; count++;
    }
    zwlr_screencopy_frame_v1_destroy(f);
  }
  put((int64_t)(now() * 60 / 1000 - beat + .5) - at); fflush(stdout);
  fprintf(stderr, "reel: %lld pictures\n", (long long)count);
  return 0;
}
