<?php

namespace App\Cart;

use App\Catalog\Product;
use App\Money;

/**
 * A product in the cart, and how many of it.
 */
final readonly class CartItem
{
    public function __construct(
        public Product $product,
        public int $quantity,
    ) {
    }

    public function total(): Money
    {
        return $this->product->price->times($this->quantity);
    }
}
