<?php

namespace App\Catalog;

use App\Money;

/**
 * Something the store sells.
 */
final readonly class Product
{
    public function __construct(
        public string $sku,
        public string $title,
        public Money $price,
        public int $stock = 0,
    ) {
    }

    public function isAvailable(int $quantity = 1): bool
    {
        return $this->stock >= $quantity;
    }
}
