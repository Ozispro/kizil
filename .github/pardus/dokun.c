// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Ozispro
// Deneme için sanal dokunmatik ekran (uinput, 1920x1080). Komutlar satır satır girişten okunur:
//   d X Y   dokun      b X Y MS   basılı tut      s X1 Y1 X2 Y2   sürükle
#include <fcntl.h>
#include <linux/uinput.h>
#include <stdio.h>
#include <string.h>
#include <sys/ioctl.h>
#include <unistd.h>

static int fd;
static void ev(int t, int c, int v) {
    struct input_event e = {.type = t, .code = c, .value = v};
    if (write(fd, &e, sizeof e) < 0) perror("write");
}
static void at(int x, int y) {
    ev(EV_ABS, ABS_MT_POSITION_X, x); ev(EV_ABS, ABS_MT_POSITION_Y, y);
    ev(EV_ABS, ABS_X, x); ev(EV_ABS, ABS_Y, y);
}
static void down(int x, int y) {
    static int id = 1;
    ev(EV_ABS, ABS_MT_SLOT, 0); ev(EV_ABS, ABS_MT_TRACKING_ID, id++);
    at(x, y); ev(EV_KEY, BTN_TOUCH, 1); ev(EV_SYN, SYN_REPORT, 0);
}
static void up(void) {
    ev(EV_ABS, ABS_MT_TRACKING_ID, -1); ev(EV_KEY, BTN_TOUCH, 0); ev(EV_SYN, SYN_REPORT, 0);
}
static void axis(int c, int max) {
    struct uinput_abs_setup a = {.code = c, .absinfo = {.maximum = max}};
    ioctl(fd, UI_SET_ABSBIT, c); ioctl(fd, UI_ABS_SETUP, &a);
}
int main(void) {
    fd = open("/dev/uinput", O_WRONLY | O_NONBLOCK);
    if (fd < 0) { perror("/dev/uinput"); return 1; }
    ioctl(fd, UI_SET_EVBIT, EV_KEY); ioctl(fd, UI_SET_KEYBIT, BTN_TOUCH);
    ioctl(fd, UI_SET_EVBIT, EV_ABS); ioctl(fd, UI_SET_PROPBIT, INPUT_PROP_DIRECT);
    axis(ABS_X, 1919); axis(ABS_Y, 1079); axis(ABS_MT_POSITION_X, 1919); axis(ABS_MT_POSITION_Y, 1079);
    axis(ABS_MT_SLOT, 1); axis(ABS_MT_TRACKING_ID, 65535);
    struct uinput_setup s = {.id = {.bustype = BUS_USB, .vendor = 1, .product = 1}};
    strcpy(s.name, "kizil-dokun");
    ioctl(fd, UI_DEV_SETUP, &s); ioctl(fd, UI_DEV_CREATE);
    char l[128];
    int a, b, c, d;
    while (fgets(l, sizeof l, stdin)) {
        if (sscanf(l, "d %d %d", &a, &b) == 2) { down(a, b); usleep(80000); up(); }
        else if (sscanf(l, "b %d %d %d", &a, &b, &c) == 3) { down(a, b); usleep(c * 1000); up(); }
        else if (sscanf(l, "s %d %d %d %d", &a, &b, &c, &d) == 4) {
            down(a, b);
            for (int i = 1; i <= 20; i++) { usleep(16000); at(a + (c - a) * i / 20, b + (d - b) * i / 20); ev(EV_SYN, SYN_REPORT, 0); }
            usleep(150000); up();
        }
        usleep(50000);
    }
    ioctl(fd, UI_DEV_DESTROY);
}
