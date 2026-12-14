<?php

namespace Tests;

use App\Cart\Cart;
use App\Catalog\Product;
use App\Money;
use App\Pricing\PercentOff;
use App\Pricing\PriceCalculator;
use App\Pricing\ThirdOneFree;
use PHPUnit\Framework\TestCase;

final class PriceCalculatorTest extends TestCase
{
    public function testTheBestDiscountIsTaken(): void
    {
        $cart = new Cart();
        $cart->add(new Product('CB-10', 'USB-C cable', new Money(10_00), 120), 6);

        $calculator = new PriceCalculator([
            new PercentOff(10, new Money(40_00)),
            new ThirdOneFree(),
        ]);

        self::assertSame(20_00, $calculator->discount($cart)->cents);
    }
}
