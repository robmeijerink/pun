# syntax=docker/dockerfile:1
#
# Pun's container images, built from a release's attested Linux binaries (see .github/workflows/publish-docker.yml,
# which puts them in bin/<arch>/pun after checking their checksums and attestations). Nothing is compiled here.
#
#   pun:<version>             --target pun: Pun alone, for format, lint, analyse and check
#   pun:<version>-php<x.y>    --target php, PHP_VERSION=<x.y>: Pun on the official PHP CLI image, for install, update and scripts
#
# Each base is pinned by digest; Dependabot moves the digests, and a weekly rebuild picks up their security fixes.

ARG PHP_VERSION=8.4

# Pun is a static musl binary, so Alpine only adds git and the CA bundle.
FROM alpine:3.25@sha256:deacde40308b959536d03736c06b3d40e090189155a25fe244ec5c606cf9dc2e AS pun
ARG TARGETARCH
# git for `pun check --staged` and dirty-file runs, the CA bundle for downloads. A mounted or checked-out project is
# usually owned by another user than the container's, which git otherwise refuses as a dubious ownership.
RUN apk add --no-cache ca-certificates git \
    && git config --system --add safe.directory '*'
COPY --chmod=755 bin/${TARGETARCH}/pun /usr/local/bin/pun
RUN ln -s pun /usr/local/bin/punx && pun --version
WORKDIR /app
CMD ["pun"]

FROM php:8.3-cli-trixie@sha256:19b402dd653a148ab6f93d2d7e001d17dab084563d6236c357539e105947e6be AS php8.3-base
FROM php:8.4-cli-trixie@sha256:d651ca5519da2540f5c7c90488f6e6296a8a768abe6d379a6f53b73d5c413b89 AS php8.4-base
FROM php:8.5-cli-trixie@sha256:e33c9c494e41d56e18c4e9609b98dbdeac68682916cd7d2917582492a6e15618 AS php8.5-base

FROM php${PHP_VERSION}-base AS php
ARG TARGETARCH
# The extensions Laravel projects most often require, beyond the ones the official image already has. The -dev
# packages only build them; the runtime libraries stay.
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates git unzip \
        libicu76 libzip5 libpq5 libicu-dev libzip-dev libpq-dev \
    && docker-php-ext-install -j"$(nproc)" bcmath intl pcntl pdo_mysql pdo_pgsql zip \
    && apt-get purge -y libicu-dev libzip-dev libpq-dev \
    && apt-get autoremove -y \
    && rm -rf /var/lib/apt/lists/* \
    && git config --system --add safe.directory '*'
COPY --chmod=755 bin/${TARGETARCH}/pun /usr/local/bin/pun
RUN ln -s pun /usr/local/bin/punx && pun --version && php -m >/dev/null
WORKDIR /app
CMD ["pun"]
