<?php

namespace App\Pricing;

use App\Cart\Cart;
use App\Money;

/**
 * Something that makes a cart cheaper.
 */
interface Discount
{
    public function appliesTo(Cart $cart): bool;

    public function amount(Cart $cart): Money;
}
