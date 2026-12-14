/** A product, as the API sends it. */
export interface Product {
  sku: string;
  title: string;
  price: number;
  stock: number;
}

export class ApiError extends Error {
  constructor(readonly status: number, message: string) {
    super(message);
  }
}

async function get<T>(path: string): Promise<T> {
  const response = await fetch(`/api${path}`, {
    headers: { Accept: 'application/json' },
  });
  if (!response.ok) {
    throw new ApiError(response.status, response.statusText);
  }
  return response.json() as Promise<T>;
}

export const products = {
  all: () => get<Product[]>('/products'),
  find: (sku: string) => get<Product>(`/products/${encodeURIComponent(sku)}`),
};
