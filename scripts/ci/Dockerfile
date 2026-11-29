# Ubuntu image for CI jobs that need native packages. PR jobs pull it from ghcr.io, so they do not
# depend on Canonical's archive at run time. apt-install.sh owns the package sets; the CI image
# workflow rebuilds and publishes this weekly and when either file changes.
FROM docker.io/library/ubuntu:24.04@sha256:562111b88caa79c71391c0c4d3c2114a7d5c35915c20561fd893cb1e07929e6b

ENV LANG=C.UTF-8 \
    LC_ALL=C.UTF-8 \
    # The image has no Rust; the only rustc on PATH when Mise installs rustup is Mise's own shim.
    RUSTUP_INIT_SKIP_PATH_CHECK=yes

COPY apt-install.sh /usr/local/bin/recite-apt-install
RUN recite-apt-install base writer-native lsp-display profiling \
    && recite-apt-install --no-install-recommends package-validation \
    && rm -rf /var/lib/apt/lists/*

# Container jobs run as the hosted runner's uid, so permission checks and user lookups behave as they
# do on a runner and for writers, not as root. Passwordless sudo matches the hosted runner. GitHub
# mounts HOME at /github/home in job containers; the account's home matches it, so tools that compare
# $HOME with the passwd entry (rustup) see one home.
RUN useradd --create-home --home-dir /github/home --uid 1001 --shell /bin/bash runner \
    && echo 'runner ALL=(ALL) NOPASSWD:ALL' > /etc/sudoers.d/runner \
    && chmod 0440 /etc/sudoers.d/runner
