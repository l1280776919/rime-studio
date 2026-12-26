import { readFile, writeFile } from "node:fs/promises";

const [, , argument] = process.argv;
const checkOnly = argument === "--check";

const packageJson = JSON.parse(await readFile("package.json", "utf8"));
const expectedVersion = checkOnly ? packageJson.version : argument;

if (!expectedVersion || !/^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$/.test(expectedVersion)) {
  throw new Error("Usage: node scripts/sync-version.mjs <version> | --check");
}

const packageLock = JSON.parse(await readFile("package-lock.json", "utf8"));
const tauriConfig = JSON.parse(await readFile("src-tauri/tauri.conf.json", "utf8"));
const cargoToml = await readFile("src-tauri/Cargo.toml", "utf8");
const cargoLock = await readFile("src-tauri/Cargo.lock", "utf8");
const cargoVersion = cargoToml.match(/^version = "([^"]+)"/m)?.[1];
const cargoLockVersion = cargoLock.match(
  /\[\[package\]\]\r?\nname = "rime-studio"\r?\nversion = "([^"]+)"/,
)?.[1];

const versions = {
  "package.json": packageJson.version,
  "package-lock.json": packageLock.version,
  "package-lock.json root package": packageLock.packages?.[""]?.version,
  "src-tauri/Cargo.toml": cargoVersion,
  "src-tauri/Cargo.lock": cargoLockVersion,
  "src-tauri/tauri.conf.json": tauriConfig.version,
};

if (checkOnly) {
  // The Tauri CLI also checks these pairs, but the release build runs only on tags.
  // Report incompatible minor versions in pull requests while both locks are available.
  for (const [frontend, backend] of [
    ["@tauri-apps/api", "tauri"],
    ["@tauri-apps/plugin-opener", "tauri-plugin-opener"],
  ]) {
    const js = packageLock.packages?.[`node_modules/${frontend}`]?.version;
    const rust = cargoLock
      .split("[[package]]")
      .find((entry) => entry.trimStart().startsWith(`name = "${backend}"`))
      ?.match(/^version = "([^"]+)"/m)?.[1];
    if (!js || !rust || js.split(".", 2).join(".") !== rust.split(".", 2).join(".")) {
      throw new Error(
        `Tauri version mismatch: ${frontend} ${js ?? "missing"}, ${backend} ${rust ?? "missing"}. Update both lockfiles to the same major.minor.`,
      );
    }
  }
  const mismatches = Object.entries(versions).filter(([, version]) => version !== expectedVersion);
  if (mismatches.length > 0) {
    const details = mismatches
      .map(([file, version]) => `${file}: ${version ?? "missing"}`)
      .join("\n");
    throw new Error(`Version mismatch; expected ${expectedVersion}:\n${details}`);
  }
  console.log(`All manifests use version ${expectedVersion}`);
  process.exit(0);
}

packageJson.version = expectedVersion;
packageLock.version = expectedVersion;
if (packageLock.packages?.[""]) packageLock.packages[""].version = expectedVersion;
tauriConfig.version = expectedVersion;
const updatedCargoToml = cargoToml.replace(/^version = "[^"]+"/m, `version = "${expectedVersion}"`);
const updatedCargoLock = cargoLock.replace(
  /(\[\[package\]\]\r?\nname = "rime-studio"\r?\nversion = ")[^"]+(")/,
  `$1${expectedVersion}$2`,
);

await Promise.all([
  writeFile("package.json", `${JSON.stringify(packageJson, null, 2)}\n`),
  writeFile("package-lock.json", `${JSON.stringify(packageLock, null, 2)}\n`),
  writeFile("src-tauri/tauri.conf.json", `${JSON.stringify(tauriConfig, null, 2)}\n`),
  writeFile("src-tauri/Cargo.toml", updatedCargoToml),
  writeFile("src-tauri/Cargo.lock", updatedCargoLock),
]);

console.log(`Synced all manifests to version ${expectedVersion}`);
