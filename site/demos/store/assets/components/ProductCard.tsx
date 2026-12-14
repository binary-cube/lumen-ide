import { useState } from 'react';
import type { Product } from '../api';

interface Props {
  product: Product;
  onAdd: (product: Product, quantity: number) => void;
}

const price = new Intl.NumberFormat('en', { style: 'currency', currency: 'EUR' });

export function ProductCard({ product, onAdd }: Props) {
  const [quantity, setQuantity] = useState(1);
  const soldOut = product.stock === 0;

  return (
    <article className="product" aria-disabled={soldOut}>
      <h3>{product.title}</h3>
      <p className="product__price">{price.format(product.price / 100)}</p>
      <input
        type="number"
        min={1}
        max={product.stock}
        value={quantity}
        onChange={(event) => setQuantity(Number(event.target.value))}
      />
      <button disabled={soldOut} onClick={() => onAdd(product, quantity)}>
        {soldOut ? 'Sold out' : 'Add to cart'}
      </button>
    </article>
  );
}
