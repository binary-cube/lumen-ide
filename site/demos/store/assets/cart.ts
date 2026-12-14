import type { Product } from './api';

export interface Line {
  product: Product;
  quantity: number;
}

type Listener = (lines: readonly Line[]) => void;

/** The cart on the page: kept between visits, its listeners told of each change. */
export class CartStore {
  private lines = new Map<string, Line>();
  private listeners = new Set<Listener>();

  add(product: Product, quantity = 1): void {
    const line = this.lines.get(product.sku);
    this.lines.set(product.sku, {
      product,
      quantity: (line?.quantity ?? 0) + quantity,
    });
    this.changed();
  }

  get total(): number {
    return [...this.lines.values()].reduce(
      (sum, { product, quantity }) => sum + product.price * quantity,
      0,
    );
  }

  subscribe(listener: Listener): () => void {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  }

  private changed(): void {
    const lines = [...this.lines.values()];
    localStorage.setItem('cart', JSON.stringify(lines));
    this.listeners.forEach((listener) => listener(lines));
  }
}
