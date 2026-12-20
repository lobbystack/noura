export type SceneId =
	| 'workspace-folder'
	| 'mcp-bridge'
	| 'meeting-transcription'
	| 'rust-rewrite'
	| 'rule-of-two'
	| 'e2ee-sync'
	| 'sqlite-cache'
	| 'team-pricing'
	| 'wasm-plugins'
	| 'linux-packages';

export interface SceneAssets {
	nouraDataUrl: string;
}

/* Crisp monochrome Heroicons-style stroke icons (zero sparkle/star glyphs). */
const ICONS = {
	fileText: `<svg width="28" height="28" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8Z"/><path d="M14 3v5h5"/><path d="M9 13h6"/><path d="M9 17h4"/></svg>`,
	checkSquare: `<svg width="28" height="28" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><rect x="4" y="4" width="16" height="16" rx="3.5"/><path d="m8.5 12.2 2.4 2.4 4.8-5"/></svg>`,
	calendar: `<svg width="28" height="28" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><rect x="3.5" y="5" width="17" height="15.5" rx="3"/><path d="M8 3v4M16 3v4M3.5 10h17"/></svg>`,
	layers: `<svg width="28" height="28" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="m12 3 9 4.8-9 4.8-9-4.8Z"/><path d="m3 12.2 9 4.8 9-4.8"/><path d="m3 16.6 9 4.8 9-4.8"/></svg>`,
	orbit: `<svg width="28" height="28" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="3"/><circle cx="12" cy="12" r="8.2" stroke-dasharray="3.5 3.5"/><circle cx="18.6" cy="7.4" r="1.7" fill="currentColor" stroke="none"/></svg>`,
	terminal: `<svg width="26" height="26" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><polyline points="5 16.5 10.5 11 5 5.5"/><line x1="12.5" y1="18.5" x2="19.5" y2="18.5"/></svg>`,
	code: `<svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><polyline points="8.5 7 3.5 12 8.5 17"/><polyline points="15.5 7 20.5 12 15.5 17"/></svg>`,
	cpu: `<svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><rect x="6.5" y="6.5" width="11" height="11" rx="2.5"/><path d="M9.5 2.5v4M14.5 2.5v4M9.5 17.5v4M14.5 17.5v4M2.5 9.5h4M2.5 14.5h4M17.5 9.5h4M17.5 14.5h4"/></svg>`,
	message: `<svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M20 12.2a7.6 7.6 0 0 1-7.8 7.5 8 8 0 0 1-3.3-.7L4 20.5l1.3-4.2A7.3 7.3 0 0 1 4.4 12.2a7.6 7.6 0 0 1 7.8-7.5 7.6 7.6 0 0 1 7.8 7.5Z"/></svg>`,
	shield: `<svg width="28" height="28" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3 19 6v5c0 4.8-3.1 8.4-7 9.8-3.9-1.4-7-5-7-9.8V6l7-3Z"/><path d="m9 12 2 2 4-4"/></svg>`,
	eye: `<svg width="28" height="28" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M2.2 12S5.8 5.5 12 5.5 21.8 12 21.8 12 18.2 18.5 12 18.5 2.2 12 2.2 12Z"/><circle cx="12" cy="12" r="2.9"/></svg>`,
	globe: `<svg width="28" height="28" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="8.8"/><path d="M3.2 12h17.6"/><path d="M12 3.2a13.5 13.5 0 0 1 0 17.6"/><path d="M12 3.2a13.5 13.5 0 0 0 0 17.6"/></svg>`,
	lock: `<svg width="28" height="28" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="4.5" y="10.5" width="15" height="10" rx="2.8"/><path d="M8 10.5V8a4 4 0 0 1 8 0v2.5"/></svg>`,
	database: `<svg width="28" height="28" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><ellipse cx="12" cy="5.5" rx="7.8" ry="2.8"/><path d="M4.2 5.5v13c0 1.55 3.5 2.8 7.8 2.8s7.8-1.25 7.8-2.8v-13"/><path d="M4.2 12c0 1.55 3.5 2.8 7.8 2.8s7.8-1.25 7.8-2.8"/></svg>`,
	pkg: `<svg width="26" height="26" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round"><path d="M12 2.8 20.2 7.5v9L12 21.2l-8.2-4.7v-9Z"/><path d="M3.8 7.5 12 12.2l8.2-4.7"/><path d="M12 12.2v9"/></svg>`,
};

export const SCENE_CSS = `
	.scene-stage {
		position: relative;
		z-index: 2;
		width: 1200px;
		height: 630px;
		overflow: hidden;
	}
	.mono {
		font-family: 'SF Mono', 'SFMono-Regular', ui-monospace, Menlo, monospace;
	}
	.tabular {
		font-variant-numeric: tabular-nums;
	}

	/* Restrained Noura palette: monochrome + single #6663d8 accent */
	.ds-panel {
		background: #ffffff;
		border: 1px solid rgba(15, 15, 16, 0.08);
		box-shadow:
			0 24px 60px rgba(15, 15, 16, 0.08),
			0 6px 18px rgba(15, 15, 16, 0.04),
			inset 0 1px 0 #ffffff;
	}
	.ds-panel-front {
		background: #ffffff;
		border: 1px solid rgba(15, 15, 16, 0.09);
		box-shadow:
			0 32px 76px rgba(15, 15, 16, 0.13),
			0 8px 22px rgba(15, 15, 16, 0.055),
			inset 0 1px 0 #ffffff;
	}
	.ds-panel-recessed {
		background: rgba(255, 255, 255, 0.72);
		border: 1px solid rgba(15, 15, 16, 0.08);
		box-shadow:
			0 16px 38px rgba(15, 15, 16, 0.045),
			inset 0 1px 0 rgba(255, 255, 255, 0.92);
	}

	.ds-tile {
		width: 58px;
		height: 58px;
		border-radius: 16px;
		display: inline-flex;
		align-items: center;
		justify-content: center;
		flex-shrink: 0;
		background: #f4f4f7;
		color: #211d1d;
		border: 1px solid rgba(15, 15, 16, 0.05);
	}
	.ds-tile-md {
		width: 48px;
		height: 48px;
		border-radius: 13px;
	}
	.ds-tile-accent {
		background: #f1efff;
		color: #6663d8;
		border-color: rgba(102, 99, 216, 0.18);
	}
	.ds-tile-muted {
		background: #f4f4f7;
		color: #8c8994;
		border-color: rgba(15, 15, 16, 0.05);
	}

	.ds-pill {
		display: inline-flex;
		align-items: center;
		gap: 7px;
		padding: 8px 16px;
		border-radius: 999px;
		font-size: 19px;
		font-weight: 620;
		letter-spacing: -0.015em;
		white-space: nowrap;
		background: #f4f4f7;
		color: #636161;
		border: 1px solid rgba(15, 15, 16, 0.06);
	}
	.ds-pill-sm {
		padding: 6px 14px;
		font-size: 18px;
		border-radius: 10px;
	}
	.ds-pill-accent {
		background: #f1efff;
		color: #4f4cc4;
		border-color: rgba(102, 99, 216, 0.2);
	}
	.ds-pill-solid {
		background: #6663d8;
		color: #ffffff;
		border-color: #5b58cb;
		box-shadow: 0 10px 24px rgba(102, 99, 216, 0.28);
	}
	.ds-dot {
		width: 9px;
		height: 9px;
		border-radius: 999px;
		background: #6663d8;
		flex-shrink: 0;
	}

	/* 1. Workspace folder (DeepSeek Harness right-card vignette) */
	.ws-stack {
		position: absolute;
		left: 72px;
		top: 86px;
		width: 530px;
		display: flex;
		flex-direction: column;
		gap: 22px;
		z-index: 1;
	}
	.ws-card {
		display: flex;
		align-items: center;
		gap: 22px;
		padding: 24px 28px;
		border-radius: 24px;
	}
	.ws-card-2 { transform: translateX(26px); }
	.ws-card-3 { transform: translateX(8px); }
	.ws-name {
		font-size: 29px;
		font-weight: 680;
		color: #0f0f10;
		letter-spacing: -0.025em;
		line-height: 1.15;
	}
	.ws-sub {
		margin-top: 4px;
		font-size: 21px;
		font-weight: 500;
		color: #636161;
	}
	.ws-editor {
		position: absolute;
		right: -2px;
		bottom: -2px;
		width: 632px;
		height: 432px;
		border-radius: 30px 0 0 0;
		z-index: 3;
		display: flex;
		flex-direction: column;
		overflow: hidden;
	}
	.ws-editor-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		padding: 22px 34px;
		border-bottom: 1px solid rgba(15, 15, 16, 0.07);
		background: #f8f8fa;
	}
	.ws-editor-title {
		display: flex;
		align-items: center;
		gap: 14px;
		font-size: 24px;
		font-weight: 680;
		color: #0f0f10;
		letter-spacing: -0.02em;
	}
	.ws-editor-body {
		padding: 32px 38px;
		font-size: 25px;
		line-height: 1.72;
		color: #0f0f10;
	}
	.ws-editor-body .k { color: #6663d8; font-weight: 600; }
	.ws-editor-body .m { color: #8c8994; }
	.ws-editor-h1 {
		margin-top: 16px;
		padding-top: 18px;
		border-top: 1px solid rgba(15, 15, 16, 0.07);
		font-family: 'Manrope Variable', sans-serif;
		font-size: 27px;
		font-weight: 680;
		color: #0f0f10;
		letter-spacing: -0.025em;
	}

	/* 2. MCP bridge (cropped terminal panel + overlapping client pills, zero wires) */
	.mcp-term {
		position: absolute;
		left: 72px;
		top: 76px;
		width: 890px;
		bottom: -2px;
		border-radius: 30px 30px 0 0;
		overflow: hidden;
		z-index: 1;
	}
	.mcp-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		padding: 24px 36px;
		background: #f8f8fa;
		border-bottom: 1px solid rgba(15, 15, 16, 0.07);
	}
	.mcp-head-left {
		display: flex;
		align-items: center;
		gap: 16px;
	}
	.mcp-cmd {
		font-size: 28px;
		font-weight: 700;
		color: #0f0f10;
		letter-spacing: -0.025em;
	}
	.mcp-body {
		padding: 18px 40px 32px;
		display: flex;
		flex-direction: column;
	}
	.mcp-tool {
		padding: 28px 0;
		border-bottom: 1px solid rgba(15, 15, 16, 0.065);
		max-width: 580px;
	}
	.mcp-tool:last-child { border-bottom: 0; }
	.mcp-tool-name {
		font-size: 28px;
		font-weight: 680;
		color: #0f0f10;
		letter-spacing: -0.02em;
	}
	.mcp-tool-name .ns { color: #6663d8; }
	.mcp-tool-sub {
		margin-top: 6px;
		font-size: 21px;
		font-weight: 500;
		color: #636161;
	}
	.mcp-clients {
		position: absolute;
		right: 68px;
		top: 178px;
		width: 308px;
		display: flex;
		flex-direction: column;
		gap: 20px;
		z-index: 3;
	}
	.mcp-client-pill {
		display: flex;
		align-items: center;
		gap: 18px;
		padding: 16px 26px 16px 16px;
		border-radius: 22px;
		font-size: 27px;
		font-weight: 680;
		color: #0f0f10;
		letter-spacing: -0.025em;
	}
	.mcp-client-2 { transform: translateX(22px); }
	.mcp-client-3 { transform: translateX(6px); }

	/* 3. Meeting transcription (dark recording pill overlapping cropped standup.md) */
	.mtg-doc {
		position: absolute;
		left: 204px;
		top: 196px;
		right: -2px;
		bottom: -2px;
		border-radius: 30px 0 0 0;
		z-index: 1;
		overflow: hidden;
		display: flex;
		flex-direction: column;
	}
	.mtg-doc-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		padding: 28px 56px 24px 44px;
		border-bottom: 1px solid rgba(15, 15, 16, 0.07);
		background: #f8f8fa;
	}
	.mtg-doc-title {
		font-size: 29px;
		font-weight: 700;
		color: #0f0f10;
		letter-spacing: -0.025em;
	}
	.mtg-turns {
		padding: 40px 56px 36px 44px;
		display: flex;
		flex-direction: column;
		gap: 32px;
	}
	.mtg-turn {
		display: flex;
		align-items: center;
		gap: 20px;
	}
	.mtg-avatar {
		width: 44px;
		height: 44px;
		border-radius: 999px;
		display: inline-flex;
		align-items: center;
		justify-content: center;
		font-size: 19px;
		font-weight: 720;
		background: #f4f4f7;
		color: #211d1d;
		border: 1px solid rgba(15, 15, 16, 0.06);
		flex-shrink: 0;
	}
	.mtg-avatar-accent {
		background: #f1efff;
		color: #4f4cc4;
		border-color: rgba(102, 99, 216, 0.2);
	}
	.mtg-line {
		font-size: 27px;
		font-weight: 540;
		color: #0f0f10;
		letter-spacing: -0.02em;
		line-height: 1.3;
	}
	.mtg-pill {
		position: absolute;
		left: 72px;
		top: 86px;
		z-index: 3;
		display: flex;
		align-items: center;
		gap: 28px;
		padding: 24px 36px;
		border-radius: 30px;
		background: #16161a;
		border: 1px solid rgba(255, 255, 255, 0.1);
		box-shadow:
			0 28px 64px rgba(15, 15, 16, 0.24),
			0 8px 20px rgba(15, 15, 16, 0.12),
			inset 0 1px 0 rgba(255, 255, 255, 0.12);
	}
	.mtg-rec-dot {
		width: 14px;
		height: 14px;
		border-radius: 999px;
		background: #978eff;
		box-shadow: 0 0 0 6px rgba(151, 142, 255, 0.22);
		flex-shrink: 0;
	}
	.mtg-time {
		font-size: 42px;
		font-weight: 640;
		color: #ffffff;
		letter-spacing: -0.03em;
		line-height: 1;
	}
	.mtg-wave {
		display: flex;
		align-items: center;
		gap: 7px;
		height: 44px;
	}
	.mtg-wave span {
		width: 5px;
		border-radius: 999px;
		display: block;
	}
	.mtg-local {
		padding-left: 24px;
		border-left: 1px solid rgba(255, 255, 255, 0.14);
		font-size: 22px;
		font-weight: 560;
		color: #c8c6d2;
	}

	/* 4. Rust rewrite (cropped Cargo.toml + overlapping native binary card) */
	.rw-editor {
		position: absolute;
		left: 88px;
		top: 72px;
		right: -2px;
		bottom: -2px;
		border-radius: 30px 0 0 0;
		overflow: hidden;
		z-index: 1;
		display: flex;
		flex-direction: column;
	}
	.rw-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		padding: 24px 64px 24px 40px;
		background: #f8f8fa;
		border-bottom: 1px solid rgba(15, 15, 16, 0.07);
	}
	.rw-title {
		font-size: 28px;
		font-weight: 700;
		color: #0f0f10;
		letter-spacing: -0.025em;
	}
	.rw-body {
		padding: 38px 44px;
		display: flex;
		flex-direction: column;
		gap: 6px;
		font-size: 29px;
		line-height: 1.66;
		color: #0f0f10;
	}
	.rw-ln {
		display: flex;
		align-items: baseline;
		gap: 30px;
	}
	.rw-num {
		width: 24px;
		text-align: right;
		color: #a6a3b0;
		font-size: 23px;
		flex-shrink: 0;
	}
	.rw-sec { color: #6663d8; font-weight: 700; }
	.rw-k { color: #636161; }
	.rw-v { color: #0f0f10; font-weight: 600; }
	.rw-b { color: #4f4cc4; font-weight: 700; }
	.rw-float {
		position: absolute;
		right: 68px;
		bottom: 58px;
		width: 452px;
		padding: 30px 34px;
		border-radius: 26px;
		z-index: 3;
	}
	.rw-float-top {
		display: flex;
		align-items: center;
		justify-content: space-between;
		margin-bottom: 16px;
	}
	.rw-float-name {
		font-size: 32px;
		font-weight: 720;
		color: #0f0f10;
		letter-spacing: -0.03em;
	}
	.rw-float-sub {
		font-size: 22px;
		font-weight: 520;
		color: #636161;
	}

	/* 5. Rule of Two (DeepSeek Harness left-panel aesthetic) */
	.r2-panel {
		position: absolute;
		left: 112px;
		right: 112px;
		top: 66px;
		bottom: -2px;
		border-radius: 32px 32px 0 0;
		padding: 46px 56px 36px;
	}
	.r2-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		margin-bottom: 26px;
	}
	.r2-title {
		font-size: 42px;
		font-weight: 700;
		color: #0f0f10;
		letter-spacing: -0.035em;
		line-height: 1.1;
	}
	.r2-list {
		display: flex;
		flex-direction: column;
	}
	.r2-row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		padding: 28px 0;
		border-bottom: 1px solid rgba(15, 15, 16, 0.07);
	}
	.r2-row:last-child { border-bottom: 0; }
	.r2-left {
		display: flex;
		align-items: center;
		gap: 24px;
	}
	.r2-label {
		font-size: 30px;
		font-weight: 620;
		color: #0f0f10;
		letter-spacing: -0.025em;
	}

	/* 6. E2EE sync (clean stacked card pair, zero arrows/wires) */
	.sync-back {
		position: absolute;
		right: -2px;
		bottom: -2px;
		width: 724px;
		height: 368px;
		border-radius: 30px 0 0 0;
		background: #f8f8fa;
		border: 1px solid rgba(15, 15, 16, 0.08);
		box-shadow: 0 22px 54px rgba(15, 15, 16, 0.07);
		padding: 132px 64px 42px 86px;
		z-index: 1;
		display: flex;
		flex-direction: column;
		justify-content: space-between;
	}
	.sync-back-top {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 20px;
	}
	.sync-back-left {
		display: flex;
		align-items: center;
		gap: 22px;
	}
	.sync-title {
		font-size: 30px;
		font-weight: 700;
		color: #0f0f10;
		letter-spacing: -0.025em;
		line-height: 1.15;
	}
	.sync-sub {
		margin-top: 4px;
		font-size: 21px;
		font-weight: 500;
		color: #636161;
	}
	.sync-cipher {
		padding-top: 22px;
		border-top: 1px solid rgba(15, 15, 16, 0.07);
		display: flex;
		align-items: center;
		justify-content: space-between;
		font-size: 21px;
		color: #636161;
	}
	.sync-front {
		position: absolute;
		left: 76px;
		top: 72px;
		width: 576px;
		padding: 36px 40px;
		border-radius: 28px;
		z-index: 3;
	}
	.sync-front-head {
		display: flex;
		align-items: center;
		gap: 22px;
		margin-bottom: 26px;
	}
	.sync-front-lines {
		padding-top: 22px;
		border-top: 1px solid rgba(15, 15, 16, 0.07);
		display: flex;
		flex-direction: column;
		gap: 12px;
	}
	.sync-bar {
		height: 11px;
		border-radius: 999px;
		background: #ecebf0;
	}

	/* 7. SQLite disposable cache (canonical files prominent, index.sqlite recessed behind) */
	.sql-back {
		position: absolute;
		right: 76px;
		top: 72px;
		width: 540px;
		height: 318px;
		border-radius: 28px;
		padding: 38px 40px;
		z-index: 1;
		display: flex;
		flex-direction: column;
		justify-content: space-between;
	}
	.sql-back-top {
		display: flex;
		align-items: flex-start;
		justify-content: flex-end;
		gap: 18px;
	}
	.sql-back-row {
		display: flex;
		align-items: center;
		gap: 18px;
		margin-left: auto;
	}
	.sql-back-name {
		font-size: 29px;
		font-weight: 660;
		color: #3a3842;
		letter-spacing: -0.025em;
	}
	.sql-back-sub {
		margin-top: 4px;
		font-size: 20px;
		color: #8c8994;
	}
	.sql-skel {
		display: flex;
		flex-direction: column;
		gap: 12px;
		align-items: flex-end;
	}
	.sql-front {
		position: absolute;
		left: 76px;
		top: 210px;
		width: 560px;
		display: flex;
		flex-direction: column;
		gap: 24px;
		z-index: 3;
	}
	.sql-file {
		display: flex;
		align-items: center;
		gap: 22px;
		padding: 28px 32px;
		border-radius: 24px;
	}
	.sql-file-2 { transform: translateX(30px); }

	/* 8. Team pricing (minimalist typographic table, single Noura highlight) */
	.pr-panel {
		position: absolute;
		left: 96px;
		right: 96px;
		top: 50px;
		bottom: -2px;
		border-radius: 32px 32px 0 0;
		padding: 42px 52px 36px;
	}
	.pr-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		margin-bottom: 24px;
	}
	.pr-title {
		font-size: 38px;
		font-weight: 700;
		color: #0f0f10;
		letter-spacing: -0.035em;
	}
	.pr-rows {
		display: flex;
		flex-direction: column;
		gap: 6px;
	}
	.pr-row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		padding: 20px 24px;
		border-radius: 20px;
		border-bottom: 1px solid rgba(15, 15, 16, 0.065);
	}
	.pr-row-no-border { border-bottom: 0; }
	.pr-row-highlight {
		background: #f1efff;
		border: 1px solid rgba(102, 99, 216, 0.22);
		border-bottom-color: rgba(102, 99, 216, 0.22);
		margin-top: 8px;
	}
	.pr-name {
		font-size: 27px;
		font-weight: 660;
		color: #0f0f10;
		letter-spacing: -0.025em;
		line-height: 1.18;
	}
	.pr-scope {
		margin-top: 3px;
		font-size: 19px;
		font-weight: 500;
		color: #636161;
	}
	.pr-price {
		font-size: 31px;
		font-weight: 700;
		color: #525158;
		letter-spacing: -0.03em;
		white-space: nowrap;
	}
	.pr-price-accent {
		color: #4f4cc4;
	}

	/* 9. Wasm plugins (direct DeepSeek Harness Plugins card layout) */
	.wp-panel {
		position: absolute;
		left: 112px;
		right: 112px;
		top: 52px;
		bottom: -2px;
		border-radius: 32px 32px 0 0;
		padding: 44px 56px 28px;
	}
	.wp-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		margin-bottom: 18px;
	}
	.wp-title {
		font-size: 44px;
		font-weight: 700;
		color: #0f0f10;
		letter-spacing: -0.035em;
		line-height: 1.08;
	}
	.wp-list {
		display: flex;
		flex-direction: column;
	}
	.wp-row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		padding: 20px 0;
		border-bottom: 1px solid rgba(15, 15, 16, 0.065);
	}
	.wp-row:last-child { border-bottom: 0; }
	.wp-left {
		display: flex;
		align-items: center;
		gap: 24px;
		font-size: 31px;
		font-weight: 620;
		color: #0f0f10;
		letter-spacing: -0.025em;
	}

	/* 10. Linux packages (airy monochrome package grid) */
	.lx-panel {
		position: absolute;
		left: 112px;
		right: 112px;
		top: 60px;
		bottom: -2px;
		border-radius: 32px 32px 0 0;
		padding: 46px 56px 42px;
		display: flex;
		flex-direction: column;
	}
	.lx-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		margin-bottom: 38px;
	}
	.lx-brand {
		display: flex;
		align-items: center;
		gap: 22px;
	}
	.lx-logo {
		width: 68px;
		height: 68px;
		border-radius: 19px;
		background: #ffffff;
		border: 1px solid rgba(15, 15, 16, 0.08);
		box-shadow: 0 12px 26px rgba(15, 15, 16, 0.07);
		display: flex;
		align-items: center;
		justify-content: center;
		flex-shrink: 0;
	}
	.lx-title {
		font-size: 36px;
		font-weight: 700;
		color: #0f0f10;
		letter-spacing: -0.03em;
		line-height: 1.12;
	}
	.lx-sub {
		margin-top: 4px;
		font-size: 21px;
		font-weight: 520;
		color: #636161;
	}
	.lx-grid {
		display: grid;
		grid-template-columns: 1fr 1fr;
		gap: 20px;
	}
	.lx-pkg {
		display: flex;
		align-items: center;
		gap: 20px;
		padding: 26px 30px;
		border-radius: 22px;
		background: #f8f8fa;
		border: 1px solid rgba(15, 15, 16, 0.065);
		font-size: 29px;
		font-weight: 660;
		color: #0f0f10;
		letter-spacing: -0.025em;
	}
	.lx-pkg-icon {
		width: 48px;
		height: 48px;
		border-radius: 13px;
		background: #ffffff;
		border: 1px solid rgba(15, 15, 16, 0.07);
		color: #211d1d;
		display: inline-flex;
		align-items: center;
		justify-content: center;
		flex-shrink: 0;
	}
	.lx-foot {
		margin-top: auto;
		padding-top: 24px;
		border-top: 1px solid rgba(15, 15, 16, 0.07);
		display: flex;
		align-items: center;
		justify-content: space-between;
		font-size: 21px;
		color: #636161;
	}
`;

export function renderScene(scene: SceneId, assets: SceneAssets): string {
	switch (scene) {
		case 'workspace-folder':
			return `
			<div class="scene-stage">
				<div class="ws-stack">
					<div class="ds-panel ws-card">
						<span class="ds-tile">${ICONS.fileText}</span>
						<div>
							<div class="ws-name mono">notes.md</div>
							<div class="ws-sub">Markdown</div>
						</div>
					</div>
					<div class="ds-panel ws-card ws-card-2">
						<span class="ds-tile">${ICONS.checkSquare}</span>
						<div>
							<div class="ws-name mono">tasks.md</div>
							<div class="ws-sub">Tasks</div>
						</div>
					</div>
					<div class="ds-panel ws-card ws-card-3">
						<span class="ds-tile ds-tile-accent">${ICONS.orbit}</span>
						<div>
							<div class="ws-name mono">orb.md</div>
							<div class="ws-sub">Agent</div>
						</div>
					</div>
				</div>
				<div class="ds-panel-front ws-editor">
					<div class="ws-editor-head">
						<span class="ws-editor-title mono">orb.md</span>
						<span class="ds-pill ds-pill-sm">YAML + MD</span>
					</div>
					<div class="ws-editor-body mono">
						<div><span class="m">---</span></div>
						<div><span class="k">id:</span> 019a4f8c</div>
						<div><span class="k">type:</span> orb</div>
						<div><span class="k">links:</span> [notes, tasks]</div>
						<div><span class="m">---</span></div>
						<div class="ws-editor-h1"># Weekly brief</div>
					</div>
				</div>
			</div>`;

		case 'mcp-bridge':
			return `
			<div class="scene-stage">
				<div class="ds-panel mcp-term">
					<div class="mcp-head">
						<div class="mcp-head-left">
							<span class="ds-tile ds-tile-md ds-tile-accent">${ICONS.terminal}</span>
							<span class="mcp-cmd mono">noura mcp</span>
						</div>
						<span class="ds-pill">stdio · Local</span>
					</div>
					<div class="mcp-body">
						<div class="mcp-tool">
							<div class="mcp-tool-name mono"><span class="ns">workspace</span>.read</div>
							<div class="mcp-tool-sub">Notes, tasks, and revision hash</div>
						</div>
						<div class="mcp-tool">
							<div class="mcp-tool-name mono"><span class="ns">tasks</span>.list</div>
							<div class="mcp-tool-sub">Open action items on disk</div>
						</div>
						<div class="mcp-tool">
							<div class="mcp-tool-name mono"><span class="ns">notes</span>.create</div>
							<div class="mcp-tool-sub">Save plain Markdown files</div>
						</div>
					</div>
				</div>
				<div class="mcp-clients">
					<div class="ds-panel-front mcp-client-pill">
						<span class="ds-tile ds-tile-md">${ICONS.message}</span>
						Claude
					</div>
					<div class="ds-panel-front mcp-client-pill mcp-client-2">
						<span class="ds-tile ds-tile-md">${ICONS.code}</span>
						Cursor
					</div>
					<div class="ds-panel-front mcp-client-pill mcp-client-3">
						<span class="ds-tile ds-tile-md">${ICONS.cpu}</span>
						Ollama
					</div>
				</div>
			</div>`;

		case 'meeting-transcription': {
			const bars = [14, 26, 38, 22, 42, 30, 18, 36, 44, 28, 20, 34, 24, 16];
			const waveHtml = bars
				.map((h, i) => {
					const color =
						i < 9
							? '#ffffff'
							: i < 11
								? '#978eff'
								: 'rgba(255, 255, 255, 0.28)';
					return `<span style="height:${h}px;background:${color};"></span>`;
				})
				.join('');
			return `
			<div class="scene-stage">
				<div class="ds-panel mtg-doc">
					<div class="mtg-doc-head">
						<span class="mtg-doc-title mono">standup.md</span>
						<span class="ds-pill ds-pill-sm">Transcript</span>
					</div>
					<div class="mtg-turns">
						<div class="mtg-turn">
							<span class="mtg-avatar">M</span>
							<span class="mtg-line">Let’s lock the v1 schema today.</span>
						</div>
						<div class="mtg-turn">
							<span class="mtg-avatar mtg-avatar-accent">A</span>
							<span class="mtg-line">Tasks stay in plain Markdown.</span>
						</div>
						<div class="mtg-turn">
							<span class="mtg-avatar">M</span>
							<span class="mtg-line">No bot joined the call.</span>
						</div>
					</div>
				</div>
				<div class="mtg-pill">
					<span class="mtg-rec-dot"></span>
					<span class="mtg-time tabular">24:18</span>
					<div class="mtg-wave">${waveHtml}</div>
					<span class="mtg-local">Local</span>
				</div>
			</div>`;
		}

		case 'rust-rewrite':
			return `
			<div class="scene-stage">
				<div class="ds-panel rw-editor">
					<div class="rw-head">
						<span class="rw-title mono">Cargo.toml</span>
						<span class="ds-pill ds-pill-sm">Pure Rust</span>
					</div>
					<div class="rw-body mono">
						<div class="rw-ln"><span class="rw-num">1</span><span class="rw-sec">[workspace]</span></div>
						<div class="rw-ln"><span class="rw-num">2</span><span><span class="rw-k">members</span> = [</span></div>
						<div class="rw-ln"><span class="rw-num">3</span><span>&nbsp;&nbsp;<span class="rw-v">"crates/app-core"</span>,</span></div>
						<div class="rw-ln"><span class="rw-num">4</span><span>&nbsp;&nbsp;<span class="rw-v">"crates/app-ui"</span>,</span></div>
						<div class="rw-ln"><span class="rw-num">5</span><span>&nbsp;&nbsp;<span class="rw-v">"crates/editor-egui"</span>,</span></div>
						<div class="rw-ln"><span class="rw-num">6</span><span>]</span></div>
					</div>
				</div>
				<div class="ds-panel-front rw-float">
					<div class="rw-float-top">
						<span class="rw-float-name mono">noura</span>
						<span class="ds-pill ds-pill-accent">Native</span>
					</div>
					<div class="rw-float-sub">Single binary · No WebView</div>
				</div>
			</div>`;

		case 'rule-of-two':
			return `
			<div class="scene-stage">
				<div class="ds-panel r2-panel">
					<div class="r2-head">
						<div class="r2-title">Rule of Two</div>
						<span class="ds-pill">Sandbox</span>
					</div>
					<div class="r2-list">
						<div class="r2-row">
							<span class="r2-left">
								<span class="ds-tile">${ICONS.eye}</span>
								<span class="r2-label">Untrusted note</span>
							</span>
							<span class="ds-pill">Tainted</span>
						</div>
						<div class="r2-row">
							<span class="r2-left">
								<span class="ds-tile">${ICONS.globe}</span>
								<span class="r2-label">External tool</span>
							</span>
							<span class="ds-pill">Scoped</span>
						</div>
						<div class="r2-row">
							<span class="r2-left">
								<span class="ds-tile ds-tile-accent">${ICONS.shield}</span>
								<span class="r2-label">Approval required</span>
							</span>
							<span class="ds-pill ds-pill-solid">Review</span>
						</div>
					</div>
				</div>
			</div>`;

		case 'e2ee-sync':
			return `
			<div class="scene-stage">
				<div class="sync-back">
					<div class="sync-back-top">
						<div class="sync-back-left">
							<span class="ds-tile ds-tile-accent">${ICONS.lock}</span>
							<div>
								<div class="sync-title">E2EE · MIT sync</div>
								<div class="sync-sub">Ciphertext only</div>
							</div>
						</div>
						<span class="ds-pill ds-pill-sm">Self-host</span>
					</div>
					<div class="sync-cipher mono">
						<span>xchacha20 · 0x9f3a…e12c</span>
						<span>SQLite · Postgres</span>
					</div>
				</div>
				<div class="ds-panel-front sync-front">
					<div class="sync-front-head">
						<span class="ds-tile">${ICONS.fileText}</span>
						<div>
							<div class="sync-title mono">notes.md</div>
							<div class="sync-sub">Encrypted on device</div>
						</div>
					</div>
					<div class="sync-front-lines">
						<div class="sync-bar" style="width:92%;"></div>
						<div class="sync-bar" style="width:68%;"></div>
					</div>
				</div>
			</div>`;

		case 'sqlite-cache':
			return `
			<div class="scene-stage">
				<div class="ds-panel-recessed sql-back">
					<div class="sql-back-row">
						<span class="ds-tile ds-tile-muted">${ICONS.database}</span>
						<div>
							<div class="sql-back-name mono">index.sqlite</div>
							<div class="sql-back-sub">Rebuildable</div>
						</div>
					</div>
					<div class="sql-skel">
						<div class="sync-bar" style="width:52%;background:rgba(15,15,16,0.06);"></div>
						<div class="sync-bar" style="width:36%;background:rgba(15,15,16,0.045);"></div>
					</div>
				</div>
				<div class="sql-front">
					<div class="ds-panel-front sql-file">
						<span class="ds-tile ds-tile-accent">${ICONS.fileText}</span>
						<div>
							<div class="ws-name mono">notes.md</div>
							<div class="ws-sub">Canonical file</div>
						</div>
					</div>
					<div class="ds-panel-front sql-file sql-file-2">
						<span class="ds-tile">${ICONS.checkSquare}</span>
						<div>
							<div class="ws-name mono">tasks.md</div>
							<div class="ws-sub">Canonical file</div>
						</div>
					</div>
				</div>
			</div>`;

		case 'team-pricing':
			return `
			<div class="scene-stage">
				<div class="ds-panel pr-panel">
					<div class="pr-head">
						<div class="pr-title">10-person team</div>
						<span class="ds-pill">Annual</span>
					</div>
					<div class="pr-rows">
						<div class="pr-row">
							<div>
								<div class="pr-name">Notion Business</div>
								<div class="pr-scope">Notes, tasks, AI, meetings</div>
							</div>
							<div class="pr-price tabular">$2,400/yr</div>
						</div>
						<div class="pr-row">
							<div>
								<div class="pr-name">ClickUp Business</div>
								<div class="pr-scope">Tasks &amp; docs</div>
							</div>
							<div class="pr-price tabular">$1,440/yr</div>
						</div>
						<div class="pr-row pr-row-no-border">
							<div>
								<div class="pr-name">Obsidian Sync</div>
								<div class="pr-scope">Notes sync only</div>
							</div>
							<div class="pr-price tabular">$480/yr</div>
						</div>
						<div class="pr-row pr-row-highlight">
							<div>
								<div class="pr-name">Noura Standard</div>
								<div class="pr-scope">All-in-one · E2EE sync</div>
							</div>
							<div class="pr-price pr-price-accent tabular">$48/yr</div>
						</div>
					</div>
				</div>
			</div>`;

		case 'wasm-plugins':
			return `
			<div class="scene-stage">
				<div class="ds-panel wp-panel">
					<div class="wp-head">
						<div class="wp-title">Plugins</div>
						<span class="ds-pill mono">WIT · Sandbox</span>
					</div>
					<div class="wp-list">
						<div class="wp-row">
							<span class="wp-left">
								<span class="ds-tile">${ICONS.checkSquare}</span>
								Tasks
							</span>
							<span class="ds-pill ds-pill-sm mono">Wasm</span>
						</div>
						<div class="wp-row">
							<span class="wp-left">
								<span class="ds-tile">${ICONS.calendar}</span>
								Calendar
							</span>
							<span class="ds-pill ds-pill-sm mono">Wasm</span>
						</div>
						<div class="wp-row">
							<span class="wp-left">
								<span class="ds-tile">${ICONS.layers}</span>
								Projects
							</span>
							<span class="ds-pill ds-pill-sm mono">Wasm</span>
						</div>
						<div class="wp-row">
							<span class="wp-left">
								<span class="ds-tile ds-tile-accent">${ICONS.orbit}</span>
								Orbs
							</span>
							<span class="ds-pill ds-pill-sm ds-pill-accent mono">Wasm</span>
						</div>
					</div>
				</div>
			</div>`;

		case 'linux-packages':
			return `
			<div class="scene-stage">
				<div class="ds-panel lx-panel">
					<div class="lx-head">
						<div class="lx-brand">
							<span class="lx-logo">
								<img src="${assets.nouraDataUrl}" width="48" height="48" alt="" />
							</span>
							<div>
								<div class="lx-title">Noura for Linux</div>
								<div class="lx-sub">Wayland · X11</div>
							</div>
						</div>
						<span class="ds-pill ds-pill-accent">MIT</span>
					</div>
					<div class="lx-grid">
						<div class="lx-pkg">
							<span class="lx-pkg-icon">${ICONS.pkg}</span>
							AppImage
						</div>
						<div class="lx-pkg">
							<span class="lx-pkg-icon">${ICONS.pkg}</span>
							Flatpak
						</div>
						<div class="lx-pkg">
							<span class="lx-pkg-icon">${ICONS.pkg}</span>
							<span class="mono">.deb</span>
						</div>
						<div class="lx-pkg">
							<span class="lx-pkg-icon">${ICONS.pkg}</span>
							<span class="mono">.rpm</span>
						</div>
					</div>
					<div class="lx-foot">
						<span class="mono">$ noura --version</span>
						<span>Native Rust binary</span>
					</div>
				</div>
			</div>`;
	}
}
