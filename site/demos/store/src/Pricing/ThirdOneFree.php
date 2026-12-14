<?php

namespace App\Pricing;

use App\Cart\Cart;
use App\Cart\CartItem;
use App\Money;

/**
 * Three of the same product for the price of two.
 */
final class ThirdOneFree implements Discount
{
    public function appliesTo(Cart $cart): bool
    {
        return array_any($cart->items(), fn (CartItem $item) => $item->quantity >= 3);
    }

    public function amount(Cart $cart): Money
    {
        $free = new Money(0);
        foreach ($cart->items() as $item) {
            $free = $free->plus($item->product->price->times(intdiv($item->quantity, 3)));
        }

        return $free;
    }
}
