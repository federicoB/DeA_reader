/*---------------------------------------------------------------------------
  Unit tests for dea_decode edge cases not covered by the shared fixtures.
----------------------------------------------------------------------------*/

#include <math.h>
#include <stdio.h>
#include <string.h>

#include "dea_decode.h"

static int failures;

#define CHECK(cond) do { \
        if (!(cond)) { printf("FAIL %s:%d: %s\n", __FILE__, __LINE__, #cond); failures++; } \
    } while (0)

/* Frame whose indoor sensor carries the given raw 12-bit temperature. */
static void indoor_temp_frame(unsigned raw, unsigned char frame[DEA_FRAME_LEN]) {
    memset(frame, 0, DEA_FRAME_LEN);
    frame[1] = (unsigned char) ((raw & 0x0f) << 4);
    frame[2] = (unsigned char) (raw >> 4);
}

static void test_temperature_edges(void) {
    unsigned char f[DEA_FRAME_LEN];
    struct dea_readings r;

    indoor_temp_frame(0xe0c, f); /* -50.0 */
    dea_decode(f, &r);
    CHECK(r.indoor.temp_valid && fabsf(r.indoor.temperature_c + 50.0f) < 0.01f);

    indoor_temp_frame(0xe0b, f); /* -50.1 */
    dea_decode(f, &r);
    CHECK(!r.indoor.temp_valid);

    indoor_temp_frame(0x2bc, f); /* 70.0 */
    dea_decode(f, &r);
    CHECK(r.indoor.temp_valid && fabsf(r.indoor.temperature_c - 70.0f) < 0.01f);

    indoor_temp_frame(0x2bd, f); /* 70.1 */
    dea_decode(f, &r);
    CHECK(!r.indoor.temp_valid);
}

static void test_humidity_non_bcd(void) {
    unsigned char f[DEA_FRAME_LEN] = {0};
    struct dea_readings r;

    f[0] = 0x5a; /* units digit 0xa is not BCD */
    dea_decode(f, &r);
    CHECK(!r.indoor.humidity_valid);
}

static void test_frames_match(void) {
    unsigned char a[DEA_FRAME_LEN], b[DEA_FRAME_LEN];
    int i;

    for (i = 0; i < DEA_FRAME_LEN; i++)
        a[i] = (unsigned char) i;

    memcpy(b, a, DEA_FRAME_LEN);
    b[25] ^= 0xff; /* station clock */
    CHECK(dea_frames_match(a, b));

    memcpy(b, a, DEA_FRAME_LEN);
    b[5] ^= 0xff; /* sensor data */
    CHECK(!dea_frames_match(a, b));

    memcpy(b, a, DEA_FRAME_LEN);
    b[40] ^= 0xff; /* past the compared range */
    CHECK(dea_frames_match(a, b));
}

static void test_assemble_never_overflows(void) {
    unsigned char packets[20][DEA_PACKET_LEN];
    unsigned char frame[DEA_FRAME_LEN + 1];
    int i;

    memset(packets, 0xaa, sizeof(packets));
    for (i = 0; i < 20; i++)
        packets[i][0] = 7;
    frame[DEA_FRAME_LEN] = 0x55; /* guard byte */
    CHECK(dea_assemble(packets, 20, frame) == DEA_OK);
    CHECK(frame[DEA_FRAME_LEN] == 0x55);
}

int main(void) {
    test_temperature_edges();
    test_humidity_non_bcd();
    test_frames_match();
    test_assemble_never_overflows();
    printf(failures ? "%d failures\n" : "all unit tests passed\n", failures);
    return failures ? 1 : 0;
}
