# Ubuntu image for CI jobs that need native packages. PR jobs pull it from ghcr.io, so they do not
# depend on Canonical's archive at run time. apt-install.sh owns the package sets; the CI image
# workflow rebuilds and publishes this weekly and when either file changes.
FROM docker.io/library/ubuntu:24.04@sha256:562111b88caa79c71391c0c4d3c2114a7d5c35915c20561fd893cb1e07929e6b

ENV LANG=C.UTF-8 \
    LC_ALL=C.UTF-8

COPY apt-install.sh /usr/local/bin/recite-apt-install
RUN recite-apt-install base writer-native lsp-display profiling \
    && recite-apt-install --no-install-recommends package-validation \
    && rm -rf /var/lib/apt/lists/*
