# Run locally in a stand 1 checkout only. Default is a plan, with no I/O.
[CmdletBinding()]
param([switch]$RunOnStand1, [switch]$IncludeWarp, [string[]]$OtherBusyNames = @())

$ErrorActionPreference = 'Stop'
$suites = [ordered]@{
    'victory-gpu' = @(
        'residency::tests::physical_pressure_turns_on_at_one_and_a_half_and_off_at_two_and_a_half_gib'
        'residency::tests::bake_and_lookahead_leave_room_for_live_game_allocations'
        'residency::tests::either_constraint_enters_pressure_and_both_must_recover'
        'residency::tests::prefetch_respects_existing_budgets_and_resumes_after_recovery'
        'residency::tests::dxgi_auto_vram_tier_classification_and_policies'
        'residency::tests::env_auto_parsing_and_commit_guard'
        'pool::tests::reusable_bytes_exclude_reserved_and_resting_pieces'
        'pool::tests::reusable_bytes_track_alignment_and_block_slot_reuse'
        'pool::tests::reusable_bytes_match_free_ranges_through_allocation_and_reclaim'
        'shadow::window_tests::window_budget_evicts_oldest_only_until_it_fits'
        'shadow::window_tests::window_budget_counts_one_copy_under_several_keys_once'
        'shadow::relay_tests::a_range_stays_closed_until_every_flight_that_declared_it_is_done'
        'shadow::relay_tests::the_merge_stores_only_what_the_card_changed'
        'shadow::relay_tests::ranges_are_cut_out'
        'shadow::relay_tests::two_flights_overlapping_ranges_and_a_cpu_write_in_between'
        'shadow::relay_tests::title_bytes_not_yet_on_the_card_are_not_taken_for_shader_writes'
        'inplace::xmem_range::tests::aligns_subpage_buffers_and_rejects_overflow'
        'host::refresh_tests::unchanged_ranges_are_known'
        'watch::tests::a_view_mapped_beside_a_guarded_one_makes_it_check_again'
        'watch::tests::a_write_told_at_one_view_is_reported_at_the_others'
        'watch::tests::bits_go_at_every_view'
        'host::upload::tests::snapshot_requires_all_nonempty_inputs'
        'host::upload::tests::empty_and_copy_only_uploads_skip_scatter'
        'host::upload::tests::only_recording_failure_allows_fallback'
        'host::upload::tests::wait_requires_one_successful_path'
        'host::send::tests::kept_is_as_before_unless_asked'
        'host::send::tests::single_scan_preserves_upload_layout'
        'host::upq::tests::a_buffer_is_made_only_when_the_one_we_have_is_too_small'
        'pool::tests::staging_policy_survives_the_growth_cooldown'
        'pool::tests::staging_cooldown_allows_reuse_and_required_uploads'
        'pool::tests::ordinary_growth_failure_does_not_defer_staging'
        'pool::tests::a_deferred_large_upload_leaves_room_for_the_next_slot'
        'texture::title_memory_tests::only_picked_uploads_publish_a_transient_failure'
        'pool::tests::budget_tick_reclaims_idle_blocks_without_reusing_live_or_resting_pieces'
        'pool::tests::pieces_never_overlap_and_rest_before_they_are_used_again'
        'host::tests::deferred_upload_retries_only_its_own_marks'
        'texture::detile_retry::unchanged_input_retries_a_failed_detile_then_skips_a_completed_one'
        'texture::detile_retry::a_partial_replacement_cannot_skip_restoring_the_last_complete_input'
        'texture::detile_retry::keeps_staging_intact_when_a_later_mip_is_short'
        'texture::detile_retry::failed_watched_conversion_preserves_the_pending_upload_for_a_retry'
    )
    'victory-hle' = @(
        'modules::xmem::tests::physical_pages_map_alias_and_unmap'
        'modules::xmem::tests::runs_group_consecutive_pages_of_one_allocation'
        'modules::xmem::tests::writes_cross_runs_and_allocations'
    )
    'victory-pe' = @(
        'image::tests::parses_own_test_binary'
        'image::tests::rva_to_file_offset_maps_entry_point'
        'image::tests::rva_to_file_offset_rejects_offsets_past_4_gib'
        'image::tests::rejects_iat_outside_image'
    )
}
if ($IncludeWarp) {
    $suites['victory-gpu'] += 'inplace::xmem_range::tests::native_buffer_keeps_the_section_range_after_shadow_release'
}

if (!$RunOnStand1) {
    foreach ($pkg in $suites.Keys) {
        Write-Output "$pkg ($($suites[$pkg].Count))"
        $suites[$pkg]
    }
    return
}

if ($env:OS -ne 'Windows_NT') { throw 'Requires Windows on stand 1' }
if (!$env:CARGO_TARGET_DIR) { throw 'Set the shared CARGO_TARGET_DIR first' }
$busyNames = @('victory','RAZDA4A_XEN','fold-pass','bary-pass','pass-trace','cargo','rustc','dotnet') + $OtherBusyNames
$oldBacking = $env:VICTORY_FILE_PHYSICAL
$oldLightRefresh = $env:VICTORY_LIGHT_REFRESH
Push-Location (Join-Path $PSScriptRoot '..\victory')
try {
    $lock = $env:VICTORY_HEAVY_LOCK
    if ($lock) {
        # IsPathRooted also accepts drive-relative paths on .NET Framework.
        # Require a drive-qualified path or a UNC server/share/file path.
        if ($lock -notmatch '^(?:[A-Za-z]:[\\/]|[\\/]{2}[^\\/]+[\\/][^\\/]+[\\/])') {
            throw 'VICTORY_HEAVY_LOCK must be an absolute path to the verified shared lock'
        }
    } else {
        $common = git rev-parse --path-format=absolute --git-common-dir
        if ($LASTEXITCODE -or !$common) { throw 'Run from the project checkout or set VICTORY_HEAVY_LOCK' }
        $lock = Join-Path (Split-Path $common -Parent) 'heavy.lock'
    }
    $guard = [IO.FileStream]::new($lock, [IO.FileMode]::CreateNew, [IO.FileAccess]::ReadWrite,
        [IO.FileShare]::None, 4096, [IO.FileOptions]::DeleteOnClose)
    try {
        if (Get-Process -Name $busyNames -ErrorAction SilentlyContinue) { throw 'Stand busy' }
        $env:VICTORY_FILE_PHYSICAL = '0'
        $env:VICTORY_LIGHT_REFRESH = '1'
        foreach ($pkg in $suites.Keys) {
            $names = $suites[$pkg]
            $cargoArgs = @('test', '--offline', '--locked', '--target', 'x86_64-pc-windows-msvc',
                '-p', $pkg, '--lib', '--', '--exact', '--test-threads=1', '--color=never', '--format=pretty')
            $out = & cargo @cargoArgs @names
            $code = $LASTEXITCODE
            $out
            if ($code -ne 0) { throw "$pkg failed ($code)" }
            foreach ($name in $names) {
                if ($out -cnotcontains "test $name ... ok") { throw "Missing pass for $name" }
            }
        }
    } finally {
        $guard.Dispose()
    }
} finally {
    $env:VICTORY_FILE_PHYSICAL = $oldBacking
    $env:VICTORY_LIGHT_REFRESH = $oldLightRefresh
    Pop-Location
}
