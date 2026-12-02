# Build stage: a fully static binary (musl, with libusb compiled in)
FROM rust:1-alpine AS build
RUN apk add --no-cache musl-dev linux-headers
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release --locked

# Runtime stage: nothing but the binary
FROM scratch
COPY --from=build /src/target/release/dea_reader /dea_reader
ENV DATA_FOLDER=/data
ENTRYPOINT ["/dea_reader"]
