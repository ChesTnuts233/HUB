import type { HubCatalog } from "./model.js";

export interface CatalogReadContext {
  provider: object;
  sessionId: string;
  sequence: number;
}

/** 仅为显式 catalog.get 提供单代提交；不联网、不调度重试。 */
export class CatalogReadCoordinator {
  private generation = 0;

  invalidate(): void {
    this.generation += 1;
  }

  async read({
    context,
    isCurrent,
    load,
    onPending,
    onResult,
    onError,
  }: {
    context: CatalogReadContext;
    isCurrent: (context: CatalogReadContext) => boolean;
    load: () => Promise<HubCatalog>;
    onPending: (pending: boolean) => void;
    onResult: (catalog: HubCatalog) => void;
    onError: (error: unknown) => void;
  }): Promise<void> {
    const generation = ++this.generation;
    onPending(true);
    try {
      const catalog = await load();
      if (this.isCurrent(generation) && isCurrent(context)) onResult(catalog);
    } catch (error) {
      if (this.isCurrent(generation) && isCurrent(context)) onError(error);
    } finally {
      if (this.isCurrent(generation)) onPending(false);
    }
  }

  private isCurrent(generation: number): boolean {
    return generation === this.generation;
  }
}
