import js from "@eslint/js";
import tseslint from "typescript-eslint";

export default tseslint.config(
  {
    ignores: [
      "**/dist/**",
      "**/node_modules/**",
      "**/target/**",
      "vendor/wry-0.53.5/**",
    ],
  },
  js.configs.recommended,
  ...tseslint.configs.recommended,
);
