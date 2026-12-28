// vinput: one long-lived virtual keyboard (US evdev keymap) and pointer, driven by lines on stdin.
//   d <code> | u <code>       key down / up (evdev code)
//   m <x> <y> <w> <h>         absolute pointer position
//   b <code> <0|1>            pointer button
//   w <right> <down>          a mouse wheel, in notches; negative is left or up
//   f <right> <down>          two fingers moving on a touchpad, in pixels
//   e                         the two fingers are lifted
//   s <ms>                    sleep
//   t <word>                  prints the word and the time, in milliseconds since 1970
// After each line it waits until the desktop has handled it, so once a word is printed, everything
// before it has happened. It does not wait while two fingers are on the touchpad: real fingers do not
// pause for a slow desktop, and a pause before lifting them would be a stop, not a swipe.
#define _GNU_SOURCE
#include <stdio.h>
#include <string.h>
#include <sys/mman.h>
#include <time.h>
#include <unistd.h>
#include <wayland-client.h>
#include <xkbcommon/xkbcommon.h>
#include "vk.h"
#include "vp.h"
static struct wl_seat *seat; static struct zwp_virtual_keyboard_manager_v1 *km; static struct zwlr_virtual_pointer_manager_v1 *pm;
static void add(void *d, struct wl_registry *r, uint32_t n, const char *i, uint32_t v) {
  if (!strcmp(i, "wl_seat") && !seat) seat = wl_registry_bind(r, n, &wl_seat_interface, 1);
  if (!strcmp(i, zwp_virtual_keyboard_manager_v1_interface.name)) km = wl_registry_bind(r, n, &zwp_virtual_keyboard_manager_v1_interface, 1);
  if (!strcmp(i, zwlr_virtual_pointer_manager_v1_interface.name)) pm = wl_registry_bind(r, n, &zwlr_virtual_pointer_manager_v1_interface, 1);
}
static void del(void *d, struct wl_registry *r, uint32_t n) {}
static const struct wl_registry_listener L = {add, del};
static uint32_t now(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec * 1000 + t.tv_nsec / 1000000; }
int main(void) {
  struct wl_display *dpy = wl_display_connect(NULL); if (!dpy) return 1;
  wl_registry_add_listener(wl_display_get_registry(dpy), &L, NULL); wl_display_roundtrip(dpy);
  if (!seat || !km || !pm) { fprintf(stderr, "missing protocol\n"); return 1; }
  struct xkb_context *c = xkb_context_new(0); struct xkb_rule_names names = {.rules = "evdev", .model = "pc105", .layout = "us"};
  struct xkb_keymap *map = xkb_keymap_new_from_names(c, &names, 0); struct xkb_state *st = xkb_state_new(map);
  char *s = xkb_keymap_get_as_string(map, XKB_KEYMAP_FORMAT_TEXT_V1); size_t n = strlen(s) + 1;
  int fd = memfd_create("keymap", 0); if (write(fd, s, n) != (ssize_t)n) return 1;
  struct zwp_virtual_keyboard_v1 *k = zwp_virtual_keyboard_manager_v1_create_virtual_keyboard(km, seat);
  zwp_virtual_keyboard_v1_keymap(k, WL_KEYBOARD_KEYMAP_FORMAT_XKB_V1, fd, n);
  struct zwlr_virtual_pointer_v1 *p = zwlr_virtual_pointer_manager_v1_create_virtual_pointer(pm, seat);
  wl_display_roundtrip(dpy); char line[128], word[64]; int a, b, w, h, fingers = 0;
  while (fgets(line, sizeof line, stdin)) {
    if (sscanf(line, "d %d", &a) == 1 || sscanf(line, "u %d", &a) == 1) {
      int down = line[0] == 'd';
      zwp_virtual_keyboard_v1_key(k, now(), a, down); xkb_state_update_key(st, a + 8, down ? XKB_KEY_DOWN : XKB_KEY_UP);
      zwp_virtual_keyboard_v1_modifiers(k, xkb_state_serialize_mods(st, XKB_STATE_MODS_DEPRESSED), xkb_state_serialize_mods(st, XKB_STATE_MODS_LATCHED),
        xkb_state_serialize_mods(st, XKB_STATE_MODS_LOCKED), xkb_state_serialize_layout(st, XKB_STATE_LAYOUT_EFFECTIVE));
    } else if (sscanf(line, "m %d %d %d %d", &a, &b, &w, &h) == 4) { zwlr_virtual_pointer_v1_motion_absolute(p, now(), a, b, w, h); zwlr_virtual_pointer_v1_frame(p); }
    else if (sscanf(line, "b %d %d", &a, &b) == 2) { zwlr_virtual_pointer_v1_button(p, now(), a, b); zwlr_virtual_pointer_v1_frame(p); }
    else if (sscanf(line, "w %d %d", &a, &b) == 2 || sscanf(line, "f %d %d", &a, &b) == 2 || line[0] == 'e') {
      int steps = line[0] == 'w', by[2] = {b, a}; // axis 0 is vertical, 1 is horizontal
      for (int i = 0; i < 2; i++) {
        if (line[0] == 'e') zwlr_virtual_pointer_v1_axis_stop(p, now(), i);
        else if (by[i] && steps) zwlr_virtual_pointer_v1_axis_discrete(p, now(), i, wl_fixed_from_int(by[i] * 15), by[i]);
        else if (by[i]) zwlr_virtual_pointer_v1_axis(p, now(), i, wl_fixed_from_int(by[i]));
        else continue;
        // wlroots applies the source to the axis that was sent last.
        zwlr_virtual_pointer_v1_axis_source(p, steps ? WL_POINTER_AXIS_SOURCE_WHEEL : WL_POINTER_AXIS_SOURCE_FINGER);
      }
      zwlr_virtual_pointer_v1_frame(p); fingers = line[0] == 'f';
    } else if (sscanf(line, "t %63s", word) == 1) {
      struct timespec t; clock_gettime(CLOCK_REALTIME, &t); printf("%s %.3f\n", word, t.tv_sec * 1e3 + t.tv_nsec / 1e6); fflush(stdout);
    }
    else if (sscanf(line, "s %d", &a) == 1) { wl_display_flush(dpy); usleep(a * 1000); }
    // With no room left for more it has to wait all the same.
    if ((!fingers || wl_display_flush(dpy) < 0) && wl_display_roundtrip(dpy) < 0) return 1;
  }
}
