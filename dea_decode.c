/*---------------------------------------------------------------------------
  Decoding of the DeA weather station realtime data. See dea_decode.h.

  This source code is released for free distribution under the terms
  of the GNU General Public License.
----------------------------------------------------------------------------*/

#include "dea_decode.h"

#include <string.h>

#define MAX_PAYLOAD 7
#define COMPARE_LEN 33
#define CLOCK_FIRST 21
#define CLOCK_LAST 30
#define RAIN_INVALID 0xFFFFFFu

dea_status dea_assemble(const unsigned char packets[][DEA_PACKET_LEN], size_t n,
                        unsigned char frame[DEA_FRAME_LEN]) {
    size_t len = 0;
    size_t i;

    memset(frame, 0, DEA_FRAME_LEN);
    for (i = 0; i < n && len < DEA_FRAME_LEN; i++) {
        size_t size = packets[i][0];
        size_t take;

        if (size > MAX_PAYLOAD)
            return DEA_BAD_LENGTH;
        take = size;
        if (len + take > DEA_FRAME_LEN)
            take = DEA_FRAME_LEN - len;
        memcpy(frame + len, &packets[i][1], take);
        len += take;
    }
    return len < DEA_FRAME_LEN ? DEA_TOO_SHORT : DEA_OK;
}

/* 12-bit two's complement, tenths of a degree. Valid range -50.0 .. 70.0 C,
   checked on the integer so 70.0 is not lost to float rounding. */
static void decode_temperature(unsigned raw, struct dea_climate *c) {
    int tenths = (raw & 0x800) ? (int) raw - 0x1000 : (int) raw;

    c->temp_valid = tenths >= -500 && tenths <= 700;
    c->temperature_c = c->temp_valid ? (float) tenths / 10.0f : 0.0f;
}

/* Three BCD digits, 0..100 %. */
static void decode_humidity(unsigned raw, struct dea_climate *c) {
    unsigned hundreds = (raw >> 8) & 0x0f;
    unsigned tens = (raw >> 4) & 0x0f;
    unsigned units = raw & 0x0f;
    unsigned value = hundreds * 100 + tens * 10 + units;

    c->humidity_valid = hundreds <= 9 && tens <= 9 && units <= 9 && value <= 100;
    c->humidity_pct = c->humidity_valid ? (int) value : 0;
}

static void decode_climate(const unsigned char *b, size_t o, struct dea_climate *c) {
    decode_humidity(((unsigned) (b[o + 1] & 0x0f) << 8) | b[o], c);
    decode_temperature(((unsigned) b[o + 2] << 4) | (b[o + 1] >> 4), c);
}

void dea_decode(const unsigned char b[DEA_FRAME_LEN], struct dea_readings *out) {
    unsigned long rain;
    int ch;

    memset(out, 0, sizeof(*out));
    decode_climate(b, 0, &out->indoor);
    for (ch = 0; ch < DEA_CHANNELS; ch++)
        decode_climate(b, 3 + 3 * (size_t) ch, &out->channels[ch]);

    out->wind_avg_ms = b[12] * 0.2f;
    out->wind_direction_deg = (b[13] >> 4) * 22.5f;
    out->wind_gust_ms = (float) ((b[32] >> 4) | ((b[33] & 0x0f) << 4)) * 0.2f;

    rain = (unsigned long) (b[15] >> 4)
           | ((unsigned long) b[16] << 4)
           | ((unsigned long) b[17] << 12)
           | ((unsigned long) (b[18] & 0x0f) << 20);
    out->rain_valid = rain != RAIN_INVALID;
    out->rain_total_mm = out->rain_valid ? (float) rain * 0.25f : 0.0f;

    out->pressure_hpa = (b[18] >> 4) | (b[19] << 4);
}

int dea_frames_match(const unsigned char a[DEA_FRAME_LEN],
                     const unsigned char b[DEA_FRAME_LEN]) {
    int i;

    for (i = 0; i < COMPARE_LEN; i++) {
        if (i >= CLOCK_FIRST && i <= CLOCK_LAST)
            continue;
        if (a[i] != b[i])
            return 0;
    }
    return 1;
}

int dea_channel_present(const struct dea_climate *c) {
    return c->temp_valid || c->humidity_valid;
}

const char *dea_status_name(dea_status s) {
    switch (s) {
        case DEA_OK: return "ok";
        case DEA_TOO_SHORT: return "too_short";
        case DEA_BAD_LENGTH: return "bad_length";
    }
    return "unknown";
}
