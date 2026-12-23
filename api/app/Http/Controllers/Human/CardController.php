<?php

namespace App\Http\Controllers\Human;

use App\Http\Controllers\Controller;
use App\Models\Card;
use Illuminate\Http\Request;

class CardController extends Controller
{
    public function read(Request $request)
    {
        $data = $request->validate(['ids' => 'present|array', 'ids.*' => 'integer', 'read' => 'required|boolean']);

        // toBase: leer una tarjeta no cambia su updated_at.
        Card::whereIn('id', $data['ids'])->toBase()->update(['read_at' => $data['read'] ? now() : null]);

        return response()->json(['ok' => true]);
    }
}
