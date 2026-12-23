<?php

namespace App\Http\Controllers\Human;

use App\Http\Controllers\Controller;
use Illuminate\Http\Request;

class LeaseController extends Controller
{
    public function destroy(Request $request, int $id)
    {
        abort(501, 'Esto todavía no está disponible.');
    }
}
