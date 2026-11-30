<?php

namespace Tests;

use Illuminate\Foundation\Testing\TestCase as BaseTestCase;
use Illuminate\Support\Facades\Http;

abstract class TestCase extends BaseTestCase
{
    protected function setUp(): void
    {
        parent::setUp();

        // Laravel silently drops deprecations under test, out of reach of PHPUnit's failOnDeprecation.
        $this->withoutDeprecationHandling();
        Http::preventStrayRequests();
    }
}
