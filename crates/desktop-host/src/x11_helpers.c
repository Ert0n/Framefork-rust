#include <X11/Xlib.h>

void frame_x11_get_screen_info(
    void *display_handle,
    int *screen_out,
    unsigned long *root_out,
    int *width_out,
    int *height_out,
    unsigned long *visual_id_out
) {
    Display *display = (Display *)display_handle;
    const int screen = DefaultScreen(display);
    *screen_out = screen;
    *root_out = RootWindow(display, screen);
    *width_out = DisplayWidth(display, screen);
    *height_out = DisplayHeight(display, screen);
    *visual_id_out = XVisualIDFromVisual(DefaultVisual(display, screen));
}
