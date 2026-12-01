/*---------------------------------------------------------------------------

  FILENAME:
        deaprotocol.c

  PURPOSE:
        Fornisce il protocollo di comunicazione con la stazione meteo DeA

  NOTES:
        USB I/O and CSV output. Decoding lives in dea_decode.c.

  LICENSE:
        This source code is released for free distribution under the terms
        of the GNU General Public License.

----------------------------------------------------------------------------*/

/*  ... System include files
*/
#include <unistd.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/time.h>
#include <string.h>
#include <time.h>
#include <usb.h>


/*  ... Library include files
*/

#include <radtimeUtils.h>

/*  ... Local include files
*/
#include <deaprotocol.h>
#include <dea_decode.h>

#define DEA_MAX_PACKETS 16      // packets kept per read; extra packets are drained and ignored
#define MPS_TO_MPH 2.23694f
#define CSV_INVALID 9999        // v1 CSV convention for invalid temperature/humidity

/* Funzioni USB */
static struct usb_device *find_device(int vendor, int product) {
    struct usb_bus *bus;

    for (bus = usb_get_busses(); bus; bus = bus->next) {
        struct usb_device *dev;

        for (dev = bus->devices; dev; dev = dev->next) {
            if (dev->descriptor.idVendor == vendor
                && dev->descriptor.idProduct == product)
                return dev;
        }
    }
    return NULL;
}

static void get_time_string(char datetime[20]) {
    time_t rawtime;
    struct tm *timeinfo;

    time(&rawtime);
    timeinfo = localtime(&rawtime);
    strftime(datetime, 20, "%Y-%m-%d %H:%M:%S", timeinfo);
}

static char *build_data_filepath(const char *filename) {
    const char *folder = getenv("DATA_FOLDER");
    size_t len = (folder ? strlen(folder) + 1 : 0) + strlen(filename) + 1;

    char *filepath = malloc(len);
    if (!filepath) return NULL;

    if (folder) {
        snprintf(filepath, len, "%s/%s", folder, filename);
    } else {
        snprintf(filepath, len, "%s", filename);
    }

    return filepath;
}

/* Appends one line to a CSV file in DATA_FOLDER. Errors are logged, never fatal. */
static void append_csv(const char *filename, const char *format, ...) {
    char *path = build_data_filepath(filename);
    FILE *file;
    va_list args;

    if (!path) {
        printf("dea: out of memory building path for %s\n", filename);
        return;
    }
    file = fopen(path, "a");
    if (!file) {
        perror(path);
        free(path);
        return;
    }
    va_start(args, format);
    vfprintf(file, format, args);
    va_end(args);
    fclose(file);
    free(path);
}

static float csv_temp(const struct dea_climate *c) {
    return c->temp_valid ? c->temperature_c : CSV_INVALID;
}

static float csv_humidity(const struct dea_climate *c) {
    return c->humidity_valid ? (float) c->humidity_pct : CSV_INVALID;
}

/* Scrittura dei campioni decodificati */

static void writeRain(const char *datetime, const struct dea_readings *r) {
    // la stazione fornisce (pare) solo la pioggia cumulata in mm
    if (!r->rain_valid) {
        printf("dea: rain gauge reports no data\n");
        return;
    }
    append_csv("rain.csv", "%s, %1.2f\n", datetime, r->rain_total_mm);
    printf("dea: rain  accum %1.2f\n", r->rain_total_mm);
}

static void writeWind(const char *datetime, const struct dea_readings *r) {
    float windAvgSpeed = r->wind_avg_ms * MPS_TO_MPH;
    float windGustSpeed = r->wind_gust_ms * MPS_TO_MPH;

    append_csv("wind.csv", "%s, %1.1f, %1.1f, %3.1f\n",
               datetime, windAvgSpeed, windGustSpeed, r->wind_direction_deg);
    printf("dea: wind speed %1.1f  gust %1.1f mph  direction %3.1f\n",
           windAvgSpeed, windGustSpeed, r->wind_direction_deg);
}

static void writeTemp(const char *datetime, const struct dea_readings *r) {
    // 0 interno, canali 1,2,3 esterni
    const struct dea_climate *ch1 = &r->channels[0];
    const struct dea_climate *ch3 = &r->channels[2];
    // use channel 3 as backup for channel 1
    const struct dea_climate *temp_src = ch1->temp_valid ? ch1 : ch3;
    const struct dea_climate *hum_src = ch1->humidity_valid ? ch1 : ch3;
    int sensor;

    append_csv("internal_temp.csv", "%s, %1.1f, %2.0f\n",
               datetime, csv_temp(&r->indoor), csv_humidity(&r->indoor));
    // when the outdoor sensor connection is interrupted there is no valid temperature
    if (temp_src->temp_valid) {
        append_csv("external_temp.csv", "%s, %1.1f, %2.0f\n",
                   datetime, temp_src->temperature_c, csv_humidity(hum_src));
    }

    printf("dea: temp sensor 00  temperature %1.1f  humidity %2.0f\n",
           csv_temp(&r->indoor), csv_humidity(&r->indoor));
    for (sensor = 0; sensor < DEA_CHANNELS; sensor++) {
        const struct dea_climate *c = &r->channels[sensor];
        if (dea_channel_present(c))
            printf("dea: temp sensor %02d  temperature %1.1f  humidity %2.0f\n",
                   sensor + 1, csv_temp(c), csv_humidity(c));
        else
            printf("dea: temp sensor %02d  no data\n", sensor + 1);
    }
}

static void writePres(const char *datetime, const struct dea_readings *r) {
    // la pressione è fornita in hPa (equiv mb)
    append_csv("pressure.csv", "%s, %2.2f\n", datetime, (float) r->pressure_hpa);
    printf("dea: barometric pressure %d hPa\n", r->pressure_hpa);
}

/*
   Invio del comando per ottenere i dati RealTime e lettura dei pacchetti
   da 8 byte generati come interrupt. Restituisce il numero di pacchetti
   conservati (al massimo DEA_MAX_PACKETS).
*/
static size_t readPackets(struct usb_dev_handle *devh,
                          unsigned char packets[DEA_MAX_PACKETS][DEA_PACKET_LEN]) {
    // il comando vero e proprio è costituito da 0xff, 0xaf, il resto
    // dovrebbe essere solo padding
    // altri comandi sniffati sono:
    // 0xfa, 0xaf, = richiesta scarico datalogger
    // 0xfd, 0xaf, = stop USB
    char write_packet[8] = {0x02, (char) 0xff, (char) 0xaf, (char) 0xb8,
                            (char) 0x8c, 0x0a, (char) 0xf6, (char) 0xbc};
    unsigned char packet[DEA_PACKET_LEN];
    size_t n = 0;

    usb_control_msg(devh,
                    USB_TYPE_CLASS + USB_RECIP_INTERFACE,
                    0x09, 0x0200, 0x00, write_packet, 0x08, DEA_USB_TIMEOUT);
    usleep(500000);

    // lettura interrupt fino a quando la stazione smette di inviare pacchetti
    while (usb_interrupt_read(devh, 0x81, (char *) packet, DEA_PACKET_LEN,
                              DEA_USB_TIMEOUT) == DEA_PACKET_LEN) {
        usleep(DEA_PKT_READ_DELAY);
        if (n < DEA_MAX_PACKETS) {
            memcpy(packets[n], packet, DEA_PACKET_LEN);
            n++;
        }
    }
    return n;
}

/*
   Il ciclo di lettura della stazione consiste nell'invio di un comando
   e nella lettura del buffer. Dal log con SnoopyPro si rileva che il
   comando di lettura viene inviato due volte di seguito: il campione è
   valido solo se le due letture coincidono.
*/
static int readStationData(struct usb_dev_handle *devh) {
    unsigned char packets[DEA_MAX_PACKETS][DEA_PACKET_LEN];
    unsigned char frame1[DEA_FRAME_LEN];
    unsigned char frame2[DEA_FRAME_LEN];
    struct dea_readings readings;
    char datetime[20];
    dea_status status;
    size_t n;

    n = readPackets(devh, packets);
    status = dea_assemble(packets, n, frame1);
    if (status != DEA_OK) {
        printf("dea: first read rejected (%s, %zu packets)\n", dea_status_name(status), n);
        return ERROR;
    }

    /* ripeto il ciclo di lettura dopo circa un secondo */
    usleep(1000000);
    n = readPackets(devh, packets);
    status = dea_assemble(packets, n, frame2);
    if (status != DEA_OK) {
        printf("dea: second read rejected (%s, %zu packets)\n", dea_status_name(status), n);
        return ERROR;
    }

    if (!dea_frames_match(frame1, frame2)) {
        printf("dea: the two reads differ, sample discarded\n");
        return ERROR;
    }

    printf("dea: sample acquired\n");
    dea_decode(frame2, &readings);
    get_time_string(datetime);
    writeRain(datetime, &readings);
    writeTemp(datetime, &readings);
    writeWind(datetime, &readings);
    writePres(datetime, &readings);
    printf("dea: data decoded\n");
    return OK;
}

struct usb_dev_handle *deaInit() {
    struct usb_device *dev;
    struct usb_dev_handle *devh;
    char buf[255];
    int ret;


    /* standard libusb init functions */
    usb_init();
    usb_find_busses();
    usb_find_devices();
    dev = find_device(dea_vendorid, dea_productid);
    if (!dev) {
        printf("dea: could not find USB device\n");
        return NULL;
    }
    printf("dea: USB device found\n");
    devh = usb_open(dev);
    if (!devh) {
        printf("dea: could not open USB device\n");
        return NULL;
    }
    printf("dea: USB device opened\n");
    // detach del dispositivo dal kernel
    ret = usb_get_driver_np(devh, 0, buf, sizeof(buf));
    if (ret == 0) {
        usb_detach_kernel_driver_np(devh, 0);
    }
    /* claim the device */
    ret = usb_claim_interface(devh, 0);
    if (ret != 0) {
        printf("dea: could not claim USB device\n");
        usb_close(devh);
        return NULL;
    }
    printf("DEA station init completed ...\n");
    usb_set_altinterface(devh, 0);
    usleep(100000);

    return devh;
}

void deaExit(struct usb_dev_handle *devh) {
    int ret;
    ret = usb_release_interface(devh, 0);
    if (ret != 0)
        printf("dea: usb interface release failed with code %d\n",
               ret);
    usb_close(devh);
}

int deaReadData(struct usb_dev_handle *devh) {
    int ret;
    ret = ERROR;
    ULONG poll_int = 50000; // in microsecondi
    ULONG poll_timeout = poll_int * 1 / 2000; // tengo circa il 50% di margine
    time_t timeout = poll_timeout + time(0); // circa 50% del tempo di polling
    // riprovo a leggere i dati realtime fino
    // a quando la lettura è positiva o il timeout
    // è superato
    while (ret == ERROR) {
        // attendo un secondo
        sleep(1);
        // e provo a leggere
        ret = readStationData(devh);
        if (time(0) > timeout) {
            printf("dea: timeout!\n");
            return ERROR;
        }
    }
    return OK;
}
