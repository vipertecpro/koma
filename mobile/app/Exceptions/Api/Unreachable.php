<?php

namespace App\Exceptions\Api;

/**
 * No answer at all: no connection, a TLS failure, a timeout, or a KOMA_API_CA bundle that
 * isn't on this device.
 */
class Unreachable extends ApiFailed
{
    /**
     * @param  'unreachable'|'ca_missing'  $reason
     */
    public function __construct(string $reason = 'unreachable')
    {
        parent::__construct($reason, null, "Can't reach Koma's server. Check your connection and try again.");
    }
}
