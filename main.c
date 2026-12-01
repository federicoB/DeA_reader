#include <stdio.h>

#include "deaprotocol.h"

#define POLL_INTERVAL 60

int main() {

    struct usb_dev_handle* devh;

    // line-buffered output so logs show up immediately (e.g. in docker logs)
    setvbuf(stdout, NULL, _IOLBF, 0);

    devh = deaInit();
    if (!devh) {
        fprintf(stderr, "dea: station not available, exiting\n");
        return 1;
    }
    while (1) {
        deaReadData(devh);
        sleep(POLL_INTERVAL);
    }
    deaExit(devh);

    return 0;
}
