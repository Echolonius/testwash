# syntax=docker/dockerfile:1

FROM rust:1.85-slim-bookworm@sha256:9f841bbe9e7d8e37ceb96ed907265a3a0df7f44e3737d0b100e7907a679acb36 AS builder
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release --locked --bin testwash

FROM gcr.io/distroless/cc-debian12:nonroot@sha256:9dac0a79194e45a7da0158a9c6da57b217585af0786db3845d1f0ec1a0dd182f
LABEL org.opencontainers.image.title="testwash" \
      org.opencontainers.image.description="Fast, zero-LLM, cross-language test-weakening CI gate using tree-sitter" \
      org.opencontainers.image.source="https://github.com/Echolonius/testwash" \
      org.opencontainers.image.licenses="MIT"
COPY --from=builder /src/target/release/testwash /usr/local/bin/testwash
WORKDIR /workspace
ENTRYPOINT ["/usr/local/bin/testwash"]
