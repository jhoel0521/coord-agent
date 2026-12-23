<?php

namespace App\Http\Controllers\Human;

use App\Http\Controllers\Controller;
use Illuminate\Http\Request;

class CardController extends Controller
{
    public function read(Request $request)
    {
        abort(501, 'Esto todavía no está disponible.');
    }
}
