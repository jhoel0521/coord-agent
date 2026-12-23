<?php

namespace App\Http\Controllers\Human;

use App\Coord\Notifier;
use App\Http\Controllers\Controller;
use App\Models\PushSubscription;
use Illuminate\Http\Request;

class PushController extends Controller
{
    // El servidor envía a esta dirección: solo los servicios de avisos de los navegadores, por https.
    private const ENDPOINT = '~^https://(?:fcm\.googleapis\.com|(?:[a-z0-9-]+\.)+(?:push\.services\.mozilla\.com|notify\.windows\.com|push\.apple\.com))(?::443)?/[^\s\\\\]*$~iD';

    public function store(Request $request)
    {
        $data = $request->validate([
            'endpoint' => 'required|string|max:700',
            'keys.p256dh' => 'required|string|max:255',
            'keys.auth' => 'required|string|max:255',
        ]);
        abort_unless(preg_match(self::ENDPOINT, $data['endpoint']) === 1, 422,
            'Este navegador usa un servicio de avisos que no se admite. Active los avisos desde Chrome, Edge, Firefox o Safari.');

        PushSubscription::updateOrCreate(['endpoint' => $data['endpoint']], $data['keys']);

        return response()->json(['ok' => true]);
    }

    public function destroy(Request $request)
    {
        $data = $request->validate(['endpoint' => 'required|string|max:700']);
        PushSubscription::where('endpoint', $data['endpoint'])->delete();

        return response()->json(['ok' => true]);
    }

    /** Sale en el momento, sin mirar la hora: la persona lo está pidiendo. */
    public function test(Request $request)
    {
        $data = $request->validate(['endpoint' => 'required|string|max:700']);
        $subscription = PushSubscription::where('endpoint', $data['endpoint'])->first();
        abort_if($subscription === null, 404, 'Primero active los avisos en este dispositivo y después pruebe.');

        $status = Notifier::send([$subscription],
            Notifier::message('Aviso de prueba', 'Los avisos funcionan en este dispositivo.', '/?tab=tablero', 'prueba'));
        abort_if($status < 200 || $status >= 300, 422,
            'No se pudo entregar el aviso. Desactive los avisos en este dispositivo, actívelos otra vez y pruebe.');

        return response()->json(['ok' => true]);
    }
}
