import '@testing-library/jest-dom/vitest';
import { describe, it, expect, vi, beforeEach } from 'vitest';
import { tick } from 'svelte';
import { render, fireEvent, screen } from '@testing-library/svelte';
import ConfigPanel from './ConfigPanel.svelte';
import { config, appState } from '#lib/stores/config.svelte.ts';
import { pipeline } from '#lib/stores/pipeline.svelte.ts';

describe('ConfigPanel.svelte', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    config.conversion_mode = 'reencode';
    config.video_codec = 'libx264';
    config.preset = 'medium';
    config.reencode_concurrency = 2;
    pipeline.processingActive = false;
    appState.hardwareEncoders = {
      nvenc: true,
      amf: true,
      qsv: true,
      videotoolbox: true
    };
  });

  it('renders all inputs correctly', () => {
    render(ConfigPanel, { props: { onclearhistory: vi.fn() } });
    expect(screen.getByLabelText(/Conversion Mode/i)).toBeInTheDocument();
    expect(screen.getByLabelText(/Output Extension/i)).toBeInTheDocument();
  });

  it('updates conversion mode on mode card click', async () => {
    render(ConfigPanel, { props: { onclearhistory: vi.fn() } });
    const remuxBtn = screen.getByText('Remux').closest('button');
    await fireEvent.click(remuxBtn!);
    expect(config.conversion_mode).toBe('remux');
  });

  it('disables inputs when pipeline is active', () => {
    pipeline.processingActive = true;
    render(ConfigPanel, { props: { onclearhistory: vi.fn() } });

    // Conversion mode toggle cards should be disabled when processing is active
    const remuxBtn = screen.getByText('Remux').closest('button');
    expect(remuxBtn).toBeDisabled();

    const reencodeBtn = screen.getByText('Re-encode').closest('button');
    expect(reencodeBtn).toBeDisabled();

    const outExt = screen.getByLabelText(/Output Extension/i);
    expect(outExt).toBeDisabled();
  });

  it('calls onclearhistory when clear history button is clicked', async () => {
    const onclearhistory = vi.fn();
    render(ConfigPanel, { props: { onclearhistory } });

    const btn = screen.getByText(/Clear Processing History/i);
    await fireEvent.click(btn);

    expect(onclearhistory).toHaveBeenCalled();
  });

  it('renders different presets based on video_codec', async () => {
    config.video_codec = 'hevc_nvenc';
    const { unmount: u1 } = render(ConfigPanel);
    expect(screen.getByText('p1 (Fastest)')).toBeInTheDocument();
    u1();

    config.video_codec = 'hevc_amf';
    const { unmount: u2 } = render(ConfigPanel);
    expect(screen.getByText('speed')).toBeInTheDocument();
    u2();

    config.video_codec = 'hevc_videotoolbox';
    const { unmount: u3 } = render(ConfigPanel);
    expect(screen.getByText('default')).toBeInTheDocument();
    u3();
  });

  it('renders hardware encoder options if supported', async () => {
    const { appState } = await import('../../lib/stores/config.svelte');
    appState.hardwareEncoders = { nvenc: true, qsv: true, amf: true, videotoolbox: true };
    render(ConfigPanel, { props: { onclearhistory: vi.fn() } });

    const reencodeBtn = screen.getByText('Re-encode').closest('button');
    await fireEvent.click(reencodeBtn!);

    expect(screen.getByText(/hevc_nvenc/i)).toBeInTheDocument();
    expect(screen.getByText(/hevc_qsv/i)).toBeInTheDocument();
    expect(screen.getByText(/hevc_amf/i)).toBeInTheDocument();
    expect(screen.getByText(/hevc_videotoolbox/i)).toBeInTheDocument();
  });

  it('moves the preset to one the new encoder accepts when the encoder changes', async () => {
    config.video_codec = 'libx265';
    config.preset = 'faster';
    render(ConfigPanel, { props: { onclearhistory: vi.fn() } });

    const codecSelect = screen.getByLabelText('Video Encoder');
    await fireEvent.change(codecSelect, { target: { value: 'hevc_nvenc' } });
    expect(config.video_codec).toBe('hevc_nvenc');
    expect(config.preset).toBe('p4');

    await fireEvent.change(codecSelect, { target: { value: 'libx264' } });
    expect(config.preset).toBe('faster');
  });

  it('clamps re-encode concurrency when switching to a CPU encoder', async () => {
    config.video_codec = 'hevc_nvenc';
    config.preset = 'p4';
    config.reencode_concurrency = 4;
    render(ConfigPanel, { props: { onclearhistory: vi.fn() } });

    await fireEvent.change(screen.getByLabelText('Video Encoder'), {
      target: { value: 'libx265' }
    });
    expect(config.reencode_concurrency).toBe(2);
  });

  it('keeps a saved GPU encoder while the encoder probe is still running', async () => {
    appState.hardwareEncoders = { nvenc: false, amf: false, qsv: false, videotoolbox: false };
    config.video_codec = 'h264_nvenc';
    render(ConfigPanel, { props: { onclearhistory: vi.fn() } });
    expect(config.video_codec).toBe('h264_nvenc');

    appState.hardwareEncoders = { nvenc: true, amf: false, qsv: false, videotoolbox: false };
    await tick();
    await new Promise((r) => setTimeout(r, 0));

    expect(config.video_codec).toBe('h264_nvenc');
    expect((screen.getByLabelText('Video Encoder') as HTMLSelectElement).value).toBe('h264_nvenc');
  });
});
