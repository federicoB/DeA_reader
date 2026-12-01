#ifndef DEA_DECODE_H
#define DEA_DECODE_H
/*---------------------------------------------------------------------------
  Decoding of the DeA weather station realtime data.

  Pure functions: no USB, no files, no global state. A station read is a
  sequence of 8-byte interrupt packets; byte 0 of each packet is the number
  of valid payload bytes (0..7). The payloads joined together form a 64-byte
  frame, which is then decoded into readings.

  This source code is released for free distribution under the terms
  of the GNU General Public License.
----------------------------------------------------------------------------*/

#include <stddef.h>

#define DEA_PACKET_LEN 8
#define DEA_FRAME_LEN 64
#define DEA_CHANNELS 3

typedef enum {
    DEA_OK = 0,
    DEA_TOO_SHORT,   /* fewer than DEA_FRAME_LEN payload bytes */
    DEA_BAD_LENGTH   /* a packet declares more than 7 payload bytes */
} dea_status;

struct dea_climate {
    int temp_valid;
    float temperature_c;
    int humidity_valid;
    int humidity_pct;
};

struct dea_readings {
    struct dea_climate indoor;
    struct dea_climate channels[DEA_CHANNELS]; /* outdoor channels 1..3 */
    int pressure_hpa;
    int rain_valid;
    float rain_total_mm;
    float wind_avg_ms;
    float wind_gust_ms;
    float wind_direction_deg;
};

/* Joins the packet payloads into a frame. Bytes past DEA_FRAME_LEN are ignored. */
dea_status dea_assemble(const unsigned char packets[][DEA_PACKET_LEN], size_t n,
                        unsigned char frame[DEA_FRAME_LEN]);

/* Decodes a frame. Always succeeds; invalid values are flagged, never sentinels. */
void dea_decode(const unsigned char frame[DEA_FRAME_LEN], struct dea_readings *out);

/* True when two frames carry the same sample (station clock bytes 21..30 ignored). */
int dea_frames_match(const unsigned char a[DEA_FRAME_LEN],
                     const unsigned char b[DEA_FRAME_LEN]);

/* True when the channel reports at least one valid value. */
int dea_channel_present(const struct dea_climate *c);

const char *dea_status_name(dea_status s);

#endif
