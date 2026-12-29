// Reglas de ESLint de la interfaz: typescript-eslint en modo estricto (con tipos),
// reglas de los hooks de React y eslint-config-prettier al final para no chocar con Prettier.
import js from "@eslint/js";
import { defineConfig, globalIgnores } from "eslint/config";
import prettier from "eslint-config-prettier";
import reactHooks from "eslint-plugin-react-hooks";
import globals from "globals";
import tseslint from "typescript-eslint";

export default defineConfig(
  globalIgnores(["dist", "src-tauri"]),
  js.configs.recommended,
  tseslint.configs.strictTypeChecked,
  {
    languageOptions: {
      globals: globals.browser,
      parserOptions: {
        projectService: true,
        tsconfigRootDir: import.meta.dirname,
      },
    },
  },
  reactHooks.configs.flat.recommended,
  {
    // Los archivos .js de configuración y los scripts no tienen tipos de TypeScript.
    files: ["**/*.js", "**/*.mjs"],
    extends: [tseslint.configs.disableTypeChecked],
  },
  {
    // Los scripts corren en Node, y no en la ventana.
    files: ["scripts/**"],
    languageOptions: { globals: globals.node },
  },
  prettier,
);
