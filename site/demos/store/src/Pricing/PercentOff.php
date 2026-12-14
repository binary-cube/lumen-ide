<?php

namespace App\Pricing;

use App\Cart\Cart;
use App\Money;

/**
 * A percentage off a cart above some amount.
 */
final readonly class PercentOff implements Discount
{
    public function __construct(
        private int $percent,
        private Money $from,
    ) {
    }

    public function appliesTo(Cart $cart): bool
    {
        return $cart->subtotal()->cents >= $this->from->cents;
    }

    public function amount(Cart $cart): Money
    {
        return $cart->subtotal()->percent($this->percent);
    }
}
