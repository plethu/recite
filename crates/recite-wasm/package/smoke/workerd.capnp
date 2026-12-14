using Workerd = import "/workerd/workerd.capnp";

const config :Workerd.Config = (
  services = [(name = "smoke", worker = .worker)],
);

const worker :Workerd.Worker = (
  modules = [
    (name = "worker.js", esModule = embed "worker.js"),
    (name = "play.js", esModule = embed "play.js"),
    # Named as a bundler such as Wrangler resolves the package's exports.
    (name = "@plethu/recite-runtime", esModule = embed "../dist/recite_wasm.js"),
    (name = "@plethu/recite-runtime/runtime.wasm", wasm = embed "../dist/recite_wasm_bg.wasm"),
    (name = "runtime_surface.recitec", data = embed "../test-assets/runtime_surface.recitec"),
  ],
  compatibilityDate = "2026-12-01",
);
