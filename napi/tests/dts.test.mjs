import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { assert, test } from "vite-plus/test";

let ResolverFactory;

if (process.env.WASI_TEST) {
  const wasi = await import("../resolver.wasi.cjs");
  ResolverFactory = wasi.ResolverFactory;
} else {
  const napi = await import("../index.js");
  ResolverFactory = napi.ResolverFactory;
}

const currentDir = join(fileURLToPath(import.meta.url), "..");
const rootDir = join(currentDir, "..", "..");
const pnpmDir = join(rootDir, "fixtures", "pnpm");

const resolver = new ResolverFactory({
  conditionNames: ["import", "types"],
});

test("magic-string resolves to .d.mts", () => {
  const containingFile = join(pnpmDir, "index.ts");
  const result = resolver.resolveDtsSync(containingFile, "magic-string");
  assert.isUndefined(result.error);
  assert.match(result.path, /magic-string\.es\.d\.mts$/);
});

test("typesVersions option", () => {
  const containingFile = join(rootDir, "fixtures", "dts-resolver", "index.ts");
  const resolve = (typesVersions) =>
    new ResolverFactory({ typesVersions })
      .resolveDtsSync(containingFile, "ranged-types-versions")
      .path.replaceAll("\\", "/")
      .split("/ranged-types-versions/")[1];
  assert.equal(resolve(undefined), "ts5.6/index.d.ts");
  assert.equal(resolve(true), "ts5.6/index.d.ts");
  assert.equal(resolve(false), "index.d.ts");
  assert.equal(resolve("latest"), "index.d.ts");
  assert.equal(resolve("5.7.2"), "ts5.7/index.d.ts");
  assert.equal(resolve("6.0.3"), "index.d.ts");
});

test("versioned types condition", () => {
  const containingFile = join(rootDir, "fixtures", "dts-resolver", "index.ts");
  const resolve = (typesVersions) =>
    new ResolverFactory({ conditionNames: ["import", "types"], typesVersions })
      .resolveDtsSync(containingFile, "versioned-types-condition")
      .path.replaceAll("\\", "/")
      .split("/versioned-types-condition/")[1];
  assert.equal(resolve(undefined), "tsold/index.d.ts");
  assert.equal(resolve("latest"), "ts5.2/index.d.ts");
  assert.equal(resolve("4.9.5"), "ts4.6/index.d.ts");
});

test("versioned types conditions through the regular resolver and cloned options", async () => {
  const directory = join(rootDir, "fixtures", "dts-resolver");
  const packageDir = join(directory, "node_modules", "jotai-style", "dist");
  const original = new ResolverFactory({ conditionNames: ["types", "import"] });
  const latest = original.cloneWithOptions({
    conditionNames: ["types", "import"],
    typesVersions: "latest",
  });
  const older = latest.cloneWithOptions({
    conditionNames: ["types", "import"],
    typesVersions: "5.4.5",
  });
  const fallback = join(packageDir, "ts_version_5.5_and_above_is_required.d.ts");

  for (const [request, file] of [
    ["jotai-style", "index.d.ts"],
    ["jotai-style/utils", "utils.d.ts"],
    ["jotai-style/react/utils", "react/utils.d.ts"],
  ]) {
    assert.equal(original.sync(directory, request).path, fallback);
    assert.equal(latest.sync(directory, request).path, join(packageDir, file));
    assert.equal((await latest.async(directory, request)).path, join(packageDir, file));
    assert.equal(older.sync(directory, request).path, fallback);
    assert.equal(original.sync(directory, request).path, fallback);
  }
});
