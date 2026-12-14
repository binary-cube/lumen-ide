<?php

namespace App\Pricing;

use App\Cart\Cart;
use App\Money;

/**
 * What a cart costs, its discounts taken off.
 */
class PriceCalculator
{
    private const int FREE_SHIPPING_FROM = 50_00;

    /**
     * @param list<Discount> $discounts
     */
    public function __construct(
        private readonly array $discounts,
        private readonly Money $shipping = new Money(4_90),
    ) {
    }

    public function total(Cart $cart): Money
    {
        $total = $cart->subtotal()->minus($this->discount($cart));

        return $total->plus($this->shipping($total));
    }

    /**
     * The best discount for this cart: they don't add up.
     */
    public function discount(Cart $cart): Money
    {
        $best = new Money(0);
        foreach ($this->discounts as $discount) {
            if (!$discount->appliesTo($cart)) {
                continue;
            }
            $amount = $discount->amount($cart);
            if ($amount->cents > $best->cents) {
                $best = $amount;
            }
        }

        return $best;
    }

    private function shipping(Money $total): Money
    {
        return $total->cents >= self::FREE_SHIPPING_FROM ? new Money(0) : $this->shipping;
    }
}
