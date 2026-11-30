<?php

namespace Tests\Feature;

use Illuminate\Support\Facades\File;
use Illuminate\Support\Facades\Http;
use Tests\TestCase;

class ImportGearPtrTest extends TestCase
{
    private string $output;

    protected function setUp(): void
    {
        parent::setUp();

        $this->output = sys_get_temp_dir().DIRECTORY_SEPARATOR.'ptr-'.uniqid().'.json';
        $this->beforeApplicationDestroyed(fn () => File::delete($this->output));

        Http::fake(['*/api/builds/latest' => Http::response([
            'wow' => ['version' => '12.1.5.70961'],
            'wowt' => ['version' => '12.1.5.71200'],
            'wowxptr' => ['version' => '12.1.5.70340'],
        ])]);
    }

    public function test_deletes_the_ptr_dataset_when_no_ptr_is_ahead(): void
    {
        File::put($this->output, json_encode(['build' => '12.1.7.71087']));

        $this->artisan('gear:import', ['--ptr' => true, '--output' => $this->output])
            ->expectsOutputToContain('No PTR build is ahead of live 12.1.5.70961.')
            ->assertSuccessful();

        $this->assertFileDoesNotExist($this->output);
        Http::assertSentCount(1);
    }

    public function test_reports_no_ptr_without_a_dataset_to_delete(): void
    {
        $this->artisan('gear:import', ['--ptr' => true, '--output' => $this->output])
            ->expectsOutputToContain('No PTR build is ahead of live 12.1.5.70961.')
            ->assertSuccessful();

        $this->assertFileDoesNotExist($this->output);
    }
}
