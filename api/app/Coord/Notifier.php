<?php

namespace App\Coord;

use App\Models\Card;
use App\Models\Decision;
use App\Models\Lease;

/** Avisos push. Todavía no envía nada. */
final class Notifier
{
    public static function decisionCreated(Decision $decision): void {}

    public static function importantCard(Card $card): void {}

    public static function testKilled(Lease $reservation): void {}

    public static function personIsBack(): void {}
}
