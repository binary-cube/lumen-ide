<?php

namespace App\Cart;

use App\Catalog\Product;
use App\Money;

/**
 * What a customer is about to buy.
 */
class Cart
{
    /** @var array<string, CartItem> */
    private array $items = [];

    public function add(Product $product, int $quantity = 1): void
    {
        $already = $this->items[$product->sku]->quantity ?? 0;
        $this->items[$product->sku] = new CartItem($product, $already + $quantity);
    }

    public function remove(Product $product): void
    {
        unset($this->items[$product->sku]);
    }

    /**
     * @return list<CartItem>
     */
    public function items(): array
    {
        return array_values($this->items);
    }

    public function count(): int
    {
        return array_sum(array_map(fn (CartItem $item) => $item->quantity, $this->items));
    }

    public function subtotal(): Money
    {
        return array_reduce(
            $this->items,
            fn (Money $sum, CartItem $item) => $sum->plus($item->total()),
            new Money(0),
        );
    }

    public function isEmpty(): bool
    {
        return $this->items === [];
    }
}
