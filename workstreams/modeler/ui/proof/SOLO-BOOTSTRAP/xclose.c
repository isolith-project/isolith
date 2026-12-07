/* xclose: send WM_DELETE_WINDOW to the app window whose title contains a
 * case-insensitive substring, so eframe exits through its own Drop path
 * (owned local server stopped cleanly). Mirrors a human clicking the window
 * close button. usage: xclose <display> [title-substring]
 */
#include <X11/Xlib.h>
#include <X11/Xatom.h>
#include <ctype.h>
#include <string.h>
#include <stdio.h>
#include <stdlib.h>

static char *lower(const char *s) {
    char *r = malloc(strlen(s) + 1);
    for (size_t i = 0; s[i]; i++) r[i] = (char)tolower((unsigned char)s[i]);
    r[strlen(s)] = 0;
    return r;
}

int main(int argc, char **argv) {
    if (argc < 2) { fprintf(stderr, "usage: %s DISPLAY [title-sub]\n", argv[0]); return 2; }
    Display *d = XOpenDisplay(argv[1]);
    if (!d) { fprintf(stderr, "xclose: cannot open display %s\n", argv[1]); return 1; }
    const char *sub = argc > 2 ? argv[2] : "isolith";
    Atom WM_PROTOCOLS = XInternAtom(d, "WM_PROTOCOLS", False);
    Atom WM_DELETE = XInternAtom(d, "WM_DELETE_WINDOW", False);
    Window root = DefaultRootWindow(d), target = 0;
    Window *kids = NULL; unsigned int n = 0;
    char *needle = lower(sub);
    if (XQueryTree(d, root, &root, &root, &kids, &n)) {
        for (unsigned int i = 0; i < n && !target; i++) {
            char *name = NULL;
            if (XFetchName(d, kids[i], &name) && name) {
                char *hay = lower(name);
                if (strstr(hay, needle)) target = kids[i];
                free(hay);
            }
            if (name) XFree(name);
        }
        if (kids) XFree(kids);
    }
    free(needle);
    if (!target) { fprintf(stderr, "xclose: no window matching '%s'\n", sub); XCloseDisplay(d); return 3; }
    XEvent ev; memset(&ev, 0, sizeof ev);
    ev.xclient.type = ClientMessage;
    ev.xclient.window = target;
    ev.xclient.message_type = WM_PROTOCOLS;
    ev.xclient.format = 32;
    ev.xclient.data.l[0] = (long)WM_DELETE;
    ev.xclient.data.l[1] = CurrentTime;
    XSendEvent(d, target, False, NoEventMask, &ev);
    XFlush(d);
    XCloseDisplay(d);
    return 0;
}
