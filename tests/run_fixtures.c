/*---------------------------------------------------------------------------
  Runs every tests/fixtures/<case>.packets file through dea_assemble and
  dea_decode and compares the result with <case>.json.

  Usage: run_fixtures <fixtures directory>
  Exit status: 0 when every fixture passes, 1 otherwise.
----------------------------------------------------------------------------*/

#include <dirent.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "cJSON.h"
#include "dea_decode.h"

#define MAX_PACKETS 64
#define TOLERANCE 0.05
#define MIN_FIXTURES 12

static int failures_in_case;

static void fail(const char *name, const char *field, const char *detail) {
    printf("FAIL %s: %s %s\n", name, field, detail);
    failures_in_case++;
}

static char *read_file(const char *path) {
    FILE *f = fopen(path, "rb");
    long size;
    char *buf;

    if (!f)
        return NULL;
    fseek(f, 0, SEEK_END);
    size = ftell(f);
    rewind(f);
    buf = malloc((size_t) size + 1);
    if (buf && fread(buf, 1, (size_t) size, f) != (size_t) size) {
        free(buf);
        buf = NULL;
    }
    if (buf)
        buf[size] = '\0';
    fclose(f);
    return buf;
}

/* Returns the number of packets, or -1 on a malformed line. */
static int read_packets(const char *path, unsigned char packets[][DEA_PACKET_LEN]) {
    FILE *f = fopen(path, "r");
    char line[256];
    int n = 0;

    if (!f)
        return -1;
    while (fgets(line, sizeof(line), f)) {
        unsigned v[DEA_PACKET_LEN];
        int i;

        if (line[0] == '#' || line[0] == '\n' || line[0] == '\0')
            continue;
        if (n >= MAX_PACKETS
            || sscanf(line, "%x %x %x %x %x %x %x %x",
                      &v[0], &v[1], &v[2], &v[3], &v[4], &v[5], &v[6], &v[7]) != DEA_PACKET_LEN) {
            fclose(f);
            return -1;
        }
        for (i = 0; i < DEA_PACKET_LEN; i++)
            packets[n][i] = (unsigned char) v[i];
        n++;
    }
    fclose(f);
    return n;
}

/* Compares an optional number: JSON null must match "not valid". */
static void check_optional(const char *name, const char *field, const cJSON *expected,
                           int valid, double actual) {
    char detail[128];

    if (cJSON_IsNull(expected)) {
        if (valid) {
            snprintf(detail, sizeof(detail), "expected null, got %.2f", actual);
            fail(name, field, detail);
        }
        return;
    }
    if (!cJSON_IsNumber(expected)) {
        fail(name, field, "missing or not a number in the .json");
        return;
    }
    if (!valid) {
        snprintf(detail, sizeof(detail), "expected %.2f, got null", expected->valuedouble);
        fail(name, field, detail);
    } else if (fabs(expected->valuedouble - actual) > TOLERANCE) {
        snprintf(detail, sizeof(detail), "expected %.2f, got %.2f", expected->valuedouble, actual);
        fail(name, field, detail);
    }
}

static void check_number(const char *name, const char *field, const cJSON *expected, double actual) {
    check_optional(name, field, expected, 1, actual);
}

static void check_climate(const char *name, const char *field, const cJSON *expected,
                          const struct dea_climate *c) {
    char sub[64];

    snprintf(sub, sizeof(sub), "%s.temperature_c", field);
    check_optional(name, sub, cJSON_GetObjectItemCaseSensitive(expected, "temperature_c"),
                   c->temp_valid, c->temperature_c);
    snprintf(sub, sizeof(sub), "%s.humidity_pct", field);
    check_optional(name, sub, cJSON_GetObjectItemCaseSensitive(expected, "humidity_pct"),
                   c->humidity_valid, c->humidity_pct);
}

static void check_case(const char *dir, const char *name) {
    unsigned char packets[MAX_PACKETS][DEA_PACKET_LEN];
    unsigned char frame[DEA_FRAME_LEN];
    char path[1024];
    char *text;
    cJSON *exp;
    int n;
    dea_status status;

    snprintf(path, sizeof(path), "%s/%s.packets", dir, name);
    n = read_packets(path, packets);
    if (n < 0) {
        fail(name, "packets", "unreadable or malformed .packets file");
        return;
    }
    snprintf(path, sizeof(path), "%s/%s.json", dir, name);
    text = read_file(path);
    exp = text ? cJSON_Parse(text) : NULL;
    free(text);
    if (!exp) {
        fail(name, "json", "unreadable or malformed .json file");
        return;
    }

    status = dea_assemble(packets, (size_t) n, frame);
    if (!cJSON_IsTrue(cJSON_GetObjectItemCaseSensitive(exp, "valid"))) {
        const cJSON *reason = cJSON_GetObjectItemCaseSensitive(exp, "reason");
        const char *want = cJSON_IsString(reason) ? reason->valuestring : "?";

        if (strcmp(want, dea_status_name(status)) != 0) {
            char detail[128];
            snprintf(detail, sizeof(detail), "expected rejection '%s', got '%s'",
                     want, dea_status_name(status));
            fail(name, "reason", detail);
        }
    } else if (status != DEA_OK) {
        fail(name, "valid", dea_status_name(status));
    } else {
        struct dea_readings r;
        const cJSON *channels = cJSON_GetObjectItemCaseSensitive(exp, "channels");
        const cJSON *wind = cJSON_GetObjectItemCaseSensitive(exp, "wind");
        int ch;

        dea_decode(frame, &r);
        check_climate(name, "indoor", cJSON_GetObjectItemCaseSensitive(exp, "indoor"), &r.indoor);
        if (cJSON_GetArraySize(channels) != DEA_CHANNELS)
            fail(name, "channels", "expected an array of 3 in the .json");
        for (ch = 0; ch < DEA_CHANNELS; ch++) {
            const cJSON *c = cJSON_GetArrayItem(channels, ch);
            char field[32];

            snprintf(field, sizeof(field), "channels[%d]", ch);
            if (cJSON_IsNull(c)) {
                if (dea_channel_present(&r.channels[ch]))
                    fail(name, field, "expected null, got a reading");
            } else if (!dea_channel_present(&r.channels[ch])) {
                fail(name, field, "expected a reading, got null");
            } else {
                check_climate(name, field, c, &r.channels[ch]);
            }
        }
        check_number(name, "pressure_hpa", cJSON_GetObjectItemCaseSensitive(exp, "pressure_hpa"),
                     r.pressure_hpa);
        check_optional(name, "rain_total_mm", cJSON_GetObjectItemCaseSensitive(exp, "rain_total_mm"),
                       r.rain_valid, r.rain_total_mm);
        check_number(name, "wind.avg_ms", cJSON_GetObjectItemCaseSensitive(wind, "avg_ms"),
                     r.wind_avg_ms);
        check_number(name, "wind.gust_ms", cJSON_GetObjectItemCaseSensitive(wind, "gust_ms"),
                     r.wind_gust_ms);
        check_number(name, "wind.direction_deg",
                     cJSON_GetObjectItemCaseSensitive(wind, "direction_deg"), r.wind_direction_deg);
    }
    cJSON_Delete(exp);
}

int main(int argc, char **argv) {
    DIR *d;
    struct dirent *e;
    int cases = 0, failed = 0;

    if (argc != 2) {
        fprintf(stderr, "usage: %s <fixtures directory>\n", argv[0]);
        return 2;
    }
    d = opendir(argv[1]);
    if (!d) {
        perror(argv[1]);
        return 2;
    }
    while ((e = readdir(d)) != NULL) {
        char name[256];
        size_t len = strlen(e->d_name);
        const char *ext = ".packets";
        size_t ext_len = strlen(ext);

        if (len <= ext_len || len - ext_len >= sizeof(name)
            || strcmp(e->d_name + len - ext_len, ext) != 0)
            continue;
        memcpy(name, e->d_name, len - ext_len);
        name[len - ext_len] = '\0';

        failures_in_case = 0;
        check_case(argv[1], name);
        cases++;
        if (failures_in_case)
            failed++;
        else
            printf("ok   %s\n", name);
    }
    closedir(d);

    printf("%d fixtures, %d failed\n", cases, failed);
    if (cases < MIN_FIXTURES) {
        printf("FAIL expected at least %d fixtures\n", MIN_FIXTURES);
        return 1;
    }
    return failed ? 1 : 0;
}
