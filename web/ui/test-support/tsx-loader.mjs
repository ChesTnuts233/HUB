import { access, readFile } from "node:fs/promises";
import { fileURLToPath, URL } from "node:url";
import ts from "typescript";

export async function resolve(specifier, context, nextResolve) {
  if (specifier.endsWith(".js") && context.parentURL?.startsWith("file:")) {
    const base = new URL(specifier.slice(0, -3), context.parentURL);
    for (const extension of [".ts", ".tsx"]) {
      const candidate = new URL(`${base.pathname}${extension}`, base);
      try {
        await access(fileURLToPath(candidate));
        return nextResolve(candidate.href);
      } catch {
        // Keep searching the supported TypeScript source extensions.
      }
    }
  }
  return nextResolve(specifier, context);
}

export async function load(url, context, nextLoad) {
  if (!url.endsWith(".tsx") && !url.endsWith(".ts")) {
    return nextLoad(url, context);
  }
  const source = await readFile(new URL(url), "utf8");
  const result = ts.transpileModule(source, {
    compilerOptions: {
      jsx: ts.JsxEmit.ReactJSX,
      module: ts.ModuleKind.ESNext,
      target: ts.ScriptTarget.ES2022,
    },
    fileName: new URL(url).pathname,
  });
  return { format: "module", source: result.outputText, shortCircuit: true };
}
