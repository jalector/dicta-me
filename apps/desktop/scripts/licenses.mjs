// Genera `src-tauri/THIRD-PARTY-LICENSES.txt` con las licencias de todo lo que lleva la
// app (ADR 0032). Se instala junto a ella y no entra al repositorio.
//
// Uso, desde la raíz: `pnpm --dir apps/desktop run licenses`. Necesita cargo-about.
import { execFileSync, execSync } from "node:child_process";
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";

const app = path.join(import.meta.dirname, "..");
const root = path.join(app, "../..");
const manifest = path.join(app, "src-tauri/Cargo.toml");
const output = path.join(app, "src-tauri/THIRD-PARTY-LICENSES.txt");

const MAX_OUTPUT = 64 * 1024 * 1024;

/** Corre cargo desde la raíz y devuelve su salida. Si falla, el script termina ahí. */
function cargo(...args) {
  return execFileSync("cargo", args, {
    cwd: root,
    encoding: "utf8",
    maxBuffer: MAX_OUTPUT,
    stdio: ["ignore", "pipe", "inherit"],
  });
}

/** Los crates que lleva la app en Windows, agrupados por licencia. */
function crates() {
  return cargo(
    "about",
    "generate",
    "--locked",
    "--fail",
    "--manifest-path",
    manifest,
    "--config",
    path.join(root, "about.toml"),
    path.join(root, "about.hbs"),
  );
}

/** whisper.cpp viene dentro de `whisper-rs-sys`, y cargo-about solo ve el crate. */
function whisperCpp() {
  const metadata = JSON.parse(
    cargo("metadata", "--locked", "--format-version", "1"),
  );
  const sys = metadata.packages.find(({ name }) => name === "whisper-rs-sys");
  return readFileSync(
    path.join(path.dirname(sys.manifest_path), "whisper.cpp/LICENSE"),
    "utf8",
  );
}

/** Las dependencias de producción de la interfaz, con el texto de cada paquete. */
function interfacePackages() {
  const byLicense = JSON.parse(
    execSync("pnpm licenses list --prod --json", {
      cwd: app,
      encoding: "utf8",
    }),
  );
  return Object.values(byLicense)
    .flat()
    .sort((a, b) => a.name.localeCompare(b.name))
    .flatMap(({ name, homepage, paths }) =>
      paths.map((folder) => {
        const { version } = JSON.parse(
          readFileSync(path.join(folder, "package.json"), "utf8"),
        );
        const texts = readdirSync(folder)
          .filter((file) => /^licen[cs]e/i.test(file))
          .map((file) => readFileSync(path.join(folder, file), "utf8"));
        if (texts.length === 0) {
          throw new Error(`${name} ${version} no trae su archivo de licencia`);
        }
        return entry(`${name} ${version}, ${homepage}`, texts.join("\n"));
      }),
    )
    .join("\n");
}

function entry(title, text) {
  return `${"-".repeat(80)}\n${title}\n\n${text.trim()}\n`;
}

function section(title, body) {
  return `${"=".repeat(80)}\n${title}\n${"=".repeat(80)}\n\n${body.trim()}\n`;
}

const text = [
  "dicta-me se publica con licencia MIT. Incluye el software de esta lista, cada uno con\nsu propia licencia.\n",
  section("1. Crates de Rust", crates()),
  section(
    "2. Motor de voz",
    entry("whisper.cpp, https://github.com/ggml-org/whisper.cpp", whisperCpp()),
  ),
  section("3. Interfaz", interfacePackages()),
]
  .join("\n")
  .replaceAll("\r\n", "\n");

writeFileSync(output, text);
console.log(`Licencias de terceros: ${path.relative(root, output)}`);
