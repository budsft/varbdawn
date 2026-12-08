// Sends a click and key presses to the focused window through KWin's fake input protocol.
//
//   keys X Y COUNT MS
//
// Clicks at X,Y, waits, then types COUNT letters ("aeioustr" over and over) about MS milliseconds
// apart. Prints the wall-clock time of each key press in ms.
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>
#include <wayland-client.h>
#include "fake-input.h"

static struct org_kde_kwin_fake_input *input;

static void global(void *data, struct wl_registry *r, uint32_t name, const char *iface, uint32_t version)
{
    (void)data;
    if (!strcmp(iface, "org_kde_kwin_fake_input") && version >= 4)
        input = wl_registry_bind(r, name, &org_kde_kwin_fake_input_interface, 4);
}
static void global_remove(void *data, struct wl_registry *r, uint32_t name)
{
    (void)data, (void)r, (void)name;
}
static const struct wl_registry_listener listener = {global, global_remove};

int main(int argc, char **argv)
{
    static const int letters[] = {30, 18, 23, 24, 22, 31, 20, 19}; // evdev codes of a e i o u s t r
    if (argc != 5) {
        fprintf(stderr, "usage: %s X Y COUNT MS\n", argv[0]);
        return 1;
    }
    struct wl_display *d = wl_display_connect(NULL);
    if (!d) {
        fprintf(stderr, "no Wayland display\n");
        return 1;
    }
    wl_registry_add_listener(wl_display_get_registry(d), &listener, NULL);
    wl_display_roundtrip(d);
    if (!input) {
        fprintf(stderr, "the compositor has no fake input protocol\n");
        return 1;
    }
    org_kde_kwin_fake_input_authenticate(input, "varbdawn bench", "typing test");
    org_kde_kwin_fake_input_pointer_motion_absolute(input, wl_fixed_from_double(atof(argv[1])),
                                                    wl_fixed_from_double(atof(argv[2])));
    wl_display_roundtrip(d);
    usleep(100000);
    org_kde_kwin_fake_input_button(input, 272, 1); // BTN_LEFT
    wl_display_roundtrip(d);
    usleep(30000);
    org_kde_kwin_fake_input_button(input, 272, 0);
    wl_display_roundtrip(d);
    usleep(1500000);

    const int count = atoi(argv[3]), ms = atoi(argv[4]);
    for (int i = 0; i < count; i++) {
        struct timespec t;
        clock_gettime(CLOCK_REALTIME, &t);
        printf("%.3f\n", t.tv_sec * 1e3 + t.tv_nsec / 1e6);
        org_kde_kwin_fake_input_keyboard_key(input, letters[i % 8], 1);
        org_kde_kwin_fake_input_keyboard_key(input, letters[i % 8], 0);
        wl_display_flush(d);
        usleep((ms + i * 37 % 17) * 1000); // uneven, so it can't fall in step with the display
    }
    wl_display_roundtrip(d);
    return 0;
}
