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

const ICONS = {
	folder: `<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z"/></svg>`,
	terminal: `<svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="4 17 10 11 4 5"/><line x1="12" y1="19" x2="20" y2="19"/></svg>`,
	spark: `<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3l1.9 5.8a2 2 0 0 0 1.3 1.3L21 12l-5.8 1.9a2 2 0 0 0-1.3 1.3L12 21l-1.9-5.8a2 2 0 0 0-1.3-1.3L3 12l5.8-1.9a2 2 0 0 0 1.3-1.3Z"/></svg>`,
	cursor: `<svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 3l14 9-6 2-3 6Z"/></svg>`,
	cpu: `<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="6" y="6" width="12" height="12" rx="2"/><path d="M9 2v4M15 2v4M9 18v4M15 18v4M2 9h4M2 15h4M18 9h4M18 15h4"/></svg>`,
	mic: `<svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="9" y="3" width="6" height="11" rx="3"/><path d="M5 11a7 7 0 0 0 14 0M12 18v3M8 21h8"/></svg>`,
	arrowRight: `<svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12h14"/><path d="M13 6l6 6-6 6"/></svg>`,
	shield: `<svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3l7 3v5c0 5-3.2 8.7-7 10-3.8-1.3-7-5-7-10V6l7-3Z"/><path d="M9 12l2 2 4-4"/></svg>`,
	eye: `<svg width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7-10-7-10-7Z"/><circle cx="12" cy="12" r="3"/></svg>`,
	globe: `<svg width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"/><path d="M3 12h18"/><path d="M12 3a14 14 0 0 1 0 18"/><path d="M12 3a14 14 0 0 0 0 18"/></svg>`,
	lock: `<svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><rect x="5" y="11" width="14" height="10" rx="2"/><path d="M8 11V8a4 4 0 0 1 8 0v3"/></svg>`,
	server: `<svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="4" width="18" height="6" rx="2"/><rect x="3" y="14" width="18" height="6" rx="2"/><circle cx="7.5" cy="7" r="1" fill="currentColor"/><circle cx="7.5" cy="17" r="1" fill="currentColor"/></svg>`,
	refresh: `<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 12a9 9 0 0 1-15.4 6.4L3 16"/><path d="M3 12a9 9 0 0 1 15.4-6.4L21 8"/><path d="M21 3v5h-5"/><path d="M3 21v-5h5"/></svg>`,
	checkSquare: `<svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="4" y="4" width="16" height="16" rx="3"/><path d="M8.5 12.2l2.4 2.4 4.8-5"/></svg>`,
	calendar: `<svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="5" width="18" height="16" rx="2.5"/><path d="M8 3v4M16 3v4M3 10h18"/></svg>`,
	layers: `<svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polygon points="12 3 21 8 12 13 3 8 12 3"/><polyline points="3 13 12 18 21 13"/><polyline points="3 17.5 12 22 21 17.5"/></svg>`,
	orbit: `<svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="3"/><circle cx="12" cy="12" r="8" stroke-dasharray="4 3"/><circle cx="18.5" cy="7.5" r="1.6" fill="currentColor" stroke="none"/></svg>`,
	waves: `<svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><line x1="4" y1="10" x2="4" y2="14"/><line x1="8" y1="6" x2="8" y2="18"/><line x1="12" y1="3" x2="12" y2="21"/><line x1="16" y1="7" x2="16" y2="17"/><line x1="20" y1="10" x2="20" y2="14"/></svg>`,
	doc: `<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8Z"/><polyline points="14 3 14 8 19 8"/></svg>`,
	pkg: `<svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 2.5l8.5 4.9v9.2L12 21.5l-8.5-4.9V7.4L12 2.5Z"/><path d="M3.5 7.4L12 12.3l8.5-4.9"/><path d="M12 12.3v9.2"/></svg>`,
};

export const SCENE_CSS = `
	.scene-stage {
		position: relative;
		z-index: 2;
		width: 100%;
		height: 100%;
		display: flex;
		align-items: center;
		justify-content: center;
		padding: 56px 72px;
	}
	.mono {
		font-family: 'SF Mono', 'SFMono-Regular', ui-monospace, Menlo, monospace;
	}
	.sc-card {
		background: rgba(255, 255, 255, 0.94);
		border: 1px solid rgba(226, 224, 240, 0.96);
		border-radius: 22px;
		box-shadow:
			0 26px 60px rgba(44, 42, 58, 0.088),
			0 6px 18px rgba(44, 42, 58, 0.042),
			inset 0 1px 0 #ffffff;
	}
	.sc-card-soft {
		background: rgba(255, 255, 255, 0.78);
		border: 1px solid rgba(226, 224, 240, 0.88);
		border-radius: 18px;
		box-shadow:
			0 14px 32px rgba(44, 42, 58, 0.055),
			0 2px 8px rgba(44, 42, 58, 0.03),
			inset 0 1px 0 rgba(255, 255, 255, 0.92);
	}
	.sc-tile {
		width: 40px;
		height: 40px;
		border-radius: 12px;
		display: flex;
		align-items: center;
		justify-content: center;
		flex-shrink: 0;
		border: 1px solid rgba(0, 0, 0, 0.05);
		box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.75);
	}
	.sc-tile-lg {
		width: 48px;
		height: 48px;
		border-radius: 14px;
	}
	.sc-tile-sm {
		width: 34px;
		height: 34px;
		border-radius: 10px;
	}
	.t-indigo { background: #efedff; color: #5450c8; border-color: rgba(102, 99, 216, 0.16); }
	.t-emerald { background: #ecfdf5; color: #059669; border-color: rgba(16, 185, 129, 0.18); }
	.t-amber { background: #fffbeb; color: #d97706; border-color: rgba(245, 158, 11, 0.22); }
	.t-sky { background: #eff6ff; color: #2563eb; border-color: rgba(59, 130, 246, 0.18); }
	.t-rose { background: #fff1f2; color: #e11d48; border-color: rgba(244, 63, 94, 0.18); }
	.t-slate { background: #f2f2f6; color: #4f4e5c; border-color: rgba(79, 78, 92, 0.14); }
	.t-rust { background: #fff4ed; color: #c2410c; border-color: rgba(234, 88, 12, 0.2); }

	.fbadge {
		min-width: 38px;
		height: 38px;
		padding: 0 7px;
		border-radius: 10px;
		display: inline-flex;
		align-items: center;
		justify-content: center;
		font-size: 11px;
		font-weight: 800;
		letter-spacing: 0.03em;
		color: #ffffff;
		flex-shrink: 0;
		box-shadow: 0 4px 10px rgba(44, 42, 58, 0.12), inset 0 1px 0 rgba(255, 255, 255, 0.28);
	}
	.fb-md { background: linear-gradient(155deg, #5677fc, #3b5be3); }
	.fb-tsk { background: linear-gradient(155deg, #10b981, #059669); }
	.fb-cal { background: linear-gradient(155deg, #f59e0b, #d97706); }
	.fb-orb { background: linear-gradient(155deg, #7c78ec, #5854cc); }
	.fb-prj { background: linear-gradient(155deg, #0ea5e9, #0284c7); }
	.fb-db { background: linear-gradient(155deg, #64748b, #475569); }
	.fb-ts { background: linear-gradient(155deg, #94a3b8, #64748b); }
	.fb-rs { background: linear-gradient(155deg, #ea580c, #c2410c); }

	.pill {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		font-size: 12.5px;
		font-weight: 640;
		letter-spacing: -0.01em;
		padding: 5px 11px;
		border-radius: 999px;
		white-space: nowrap;
	}
	.pill-sq {
		border-radius: 8px;
		padding: 4px 9px;
		font-size: 12px;
	}
	.p-indigo { background: #efedff; color: #504cc4; border: 1px solid rgba(102, 99, 216, 0.2); }
	.p-solid {
		background: linear-gradient(180deg, #7370e4 0%, #6663d8 100%);
		color: #ffffff;
		border: 1px solid rgba(79, 76, 196, 0.35);
		box-shadow: 0 8px 20px rgba(102, 99, 216, 0.28), inset 0 1px 0 rgba(255, 255, 255, 0.24);
	}
	.p-neutral { background: #f4f4f8; color: #4e4d59; border: 1px solid rgba(220, 219, 232, 0.9); }
	.p-emerald { background: #ecfdf5; color: #047857; border: 1px solid rgba(16, 185, 129, 0.22); }
	.p-amber { background: #fffbeb; color: #b45309; border: 1px solid rgba(245, 158, 11, 0.26); }
	.p-rose { background: #fff1f2; color: #be123c; border: 1px solid rgba(244, 63, 94, 0.22); }
	.dot {
		width: 7px;
		height: 7px;
		border-radius: 999px;
		display: inline-block;
		flex-shrink: 0;
	}
	.dot-emerald { background: #10b981; }
	.dot-indigo { background: #6663d8; }
	.dot-rose { background: #e11d48; }

	/* 1. Workspace folder */
	.ws-wrap {
		position: relative;
		width: 860px;
		height: 430px;
		display: flex;
		align-items: center;
		justify-content: center;
	}
	.ws-stack {
		position: absolute;
		left: 26px;
		top: 22px;
		width: 446px;
		display: flex;
		flex-direction: column;
		gap: 12px;
	}
	.ws-header {
		display: flex;
		align-items: center;
		justify-content: space-between;
		margin-bottom: 4px;
	}
	.ws-folder-pill {
		display: inline-flex;
		align-items: center;
		gap: 9px;
		background: rgba(255, 255, 255, 0.92);
		border: 1px solid rgba(222, 220, 238, 0.95);
		border-radius: 12px;
		padding: 7px 14px;
		font-size: 14px;
		font-weight: 680;
		color: #16161a;
		box-shadow: 0 8px 20px rgba(44, 42, 58, 0.055);
	}
	.ws-folder-pill svg { color: #6663d8; }
	.ws-row {
		display: flex;
		align-items: center;
		gap: 14px;
		padding: 13px 16px;
		border-radius: 16px;
		background: rgba(255, 255, 255, 0.92);
		border: 1px solid rgba(226, 224, 240, 0.94);
		box-shadow: 0 12px 26px rgba(44, 42, 58, 0.06), inset 0 1px 0 #ffffff;
	}
	.ws-row-1 { transform: translateX(0px); }
	.ws-row-2 { transform: translateX(18px); }
	.ws-row-3 { transform: translateX(6px); }
	.ws-row-4 { transform: translateX(26px); }
	.ws-row-name {
		font-size: 16px;
		font-weight: 660;
		color: #0f0f10;
		letter-spacing: -0.02em;
	}
	.ws-row-sub {
		font-size: 12.5px;
		color: #6b6878;
		margin-top: 1px;
	}
	.ws-preview {
		position: absolute;
		right: 12px;
		bottom: 44px;
		width: 356px;
		padding: 20px 22px;
		background: rgba(255, 255, 255, 0.97);
		border: 1px solid rgba(214, 211, 236, 0.98);
		border-radius: 20px;
		box-shadow:
			0 28px 64px rgba(44, 42, 58, 0.12),
			0 6px 16px rgba(44, 42, 58, 0.05),
			inset 0 1px 0 #ffffff;
	}
	.ws-preview-top {
		display: flex;
		align-items: center;
		justify-content: space-between;
		padding-bottom: 14px;
		border-bottom: 1px solid #efedf6;
		margin-bottom: 14px;
	}
	.ws-code {
		font-size: 13px;
		line-height: 1.72;
		color: #3f3d4d;
	}
	.ws-code .k { color: #6663d8; font-weight: 600; }
	.ws-code .s { color: #059669; }
	.ws-code .m { color: #9c99ac; }
	.ws-body-lines {
		margin-top: 12px;
		padding-top: 12px;
		border-top: 1px solid #efedf6;
		display: flex;
		flex-direction: column;
		gap: 8px;
	}
	.skel-line {
		height: 8px;
		border-radius: 999px;
		background: #eceaf5;
	}

	/* 2. MCP bridge */
	.mcp-wrap {
		position: relative;
		width: 920px;
		height: 360px;
		display: flex;
		align-items: center;
		justify-content: space-between;
	}
	.mcp-wires {
		position: absolute;
		inset: 0;
		width: 920px;
		height: 360px;
		pointer-events: none;
	}
	.mcp-col-left {
		position: relative;
		z-index: 2;
		display: flex;
		flex-direction: column;
		gap: 16px;
		width: 214px;
	}
	.mcp-client {
		display: flex;
		align-items: center;
		gap: 12px;
		padding: 13px 16px;
		font-size: 16px;
		font-weight: 660;
		color: #16161a;
		letter-spacing: -0.02em;
	}
	.mcp-hub {
		position: relative;
		z-index: 3;
		width: 280px;
		padding: 28px 28px 26px;
		display: flex;
		flex-direction: column;
		align-items: center;
		text-align: center;
		gap: 12px;
		border-color: rgba(102, 99, 216, 0.28);
	}
	.mcp-hub-title {
		font-size: 23px;
		font-weight: 700;
		color: #0f0f10;
		letter-spacing: -0.03em;
	}
	.mcp-col-right {
		position: relative;
		z-index: 2;
		display: flex;
		flex-direction: column;
		gap: 16px;
		width: 234px;
	}
	.mcp-file {
		display: flex;
		align-items: center;
		gap: 13px;
		padding: 15px 16px;
	}

	/* 3. Meeting transcription */
	.mtg-wrap {
		position: relative;
		width: 860px;
		height: 410px;
	}
	.mtg-audio {
		position: absolute;
		left: 16px;
		top: 24px;
		width: 492px;
		padding: 24px 26px 26px;
	}
	.mtg-audio-top {
		display: flex;
		align-items: center;
		justify-content: space-between;
		margin-bottom: 26px;
	}
	.mtg-timer {
		font-size: 32px;
		font-weight: 680;
		letter-spacing: -0.03em;
		color: #0f0f10;
		font-variant-numeric: tabular-nums;
	}
	.mtg-wave {
		display: flex;
		align-items: center;
		justify-content: space-between;
		height: 78px;
		gap: 6px;
		margin-bottom: 22px;
	}
	.mtg-wave span {
		flex: 1;
		border-radius: 999px;
	}
	.mtg-audio-foot {
		display: flex;
		align-items: center;
		gap: 10px;
	}
	.mtg-doc {
		position: absolute;
		right: 16px;
		bottom: 20px;
		width: 392px;
		padding: 22px 24px;
		background: rgba(255, 255, 255, 0.98);
		border: 1px solid rgba(214, 211, 236, 0.98);
		border-radius: 22px;
		box-shadow:
			0 28px 66px rgba(44, 42, 58, 0.13),
			0 8px 18px rgba(44, 42, 58, 0.05),
			inset 0 1px 0 #ffffff;
	}
	.mtg-doc-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		padding-bottom: 14px;
		border-bottom: 1px solid #efedf6;
		margin-bottom: 16px;
	}
	.mtg-turn {
		display: flex;
		gap: 11px;
		margin-bottom: 14px;
	}
	.mtg-turn:last-child { margin-bottom: 0; }
	.mtg-speaker {
		font-size: 11px;
		font-weight: 700;
		padding: 3px 8px;
		border-radius: 7px;
		height: 22px;
		display: inline-flex;
		align-items: center;
		flex-shrink: 0;
	}

	/* 4. Rust rewrite */
	.rw-wrap {
		display: flex;
		align-items: center;
		justify-content: center;
		gap: 0;
		position: relative;
	}
	.rw-old {
		width: 374px;
		padding: 32px 46px 32px 30px;
		border-radius: 20px;
		background: rgba(247, 246, 252, 0.88);
		border: 1px solid rgba(218, 216, 232, 0.92);
		box-shadow: 0 12px 28px rgba(44, 42, 58, 0.055);
		margin-right: -12px;
		opacity: 0.92;
	}
	.rw-arrow {
		position: relative;
		z-index: 4;
		width: 58px;
		height: 58px;
		border-radius: 999px;
		background: #ffffff;
		border: 1px solid rgba(220, 218, 238, 0.96);
		box-shadow: 0 14px 32px rgba(44, 42, 58, 0.11);
		display: flex;
		align-items: center;
		justify-content: center;
		color: #6663d8;
		flex-shrink: 0;
	}
	.rw-new {
		position: relative;
		z-index: 2;
		width: 416px;
		padding: 36px 32px 36px 46px;
		margin-left: -12px;
		border-color: rgba(102, 99, 216, 0.28);
		box-shadow:
			0 28px 66px rgba(44, 42, 58, 0.12),
			0 6px 18px rgba(102, 99, 216, 0.07),
			inset 0 1px 0 #ffffff;
	}
	.rw-head {
		display: flex;
		align-items: center;
		gap: 14px;
		margin-bottom: 18px;
	}
	.rw-title-old {
		font-size: 21px;
		font-weight: 660;
		color: #5c5a6a;
		letter-spacing: -0.025em;
	}
	.rw-title-new {
		font-size: 25px;
		font-weight: 720;
		color: #0f0f10;
		letter-spacing: -0.03em;
	}
	.rw-pills {
		display: flex;
		flex-wrap: wrap;
		gap: 9px;
	}

	/* 5. Rule of Two */
	.r2-wrap {
		position: relative;
		width: 590px;
	}
	.r2-card {
		padding: 28px 28px 34px;
	}
	.r2-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		margin-bottom: 22px;
	}
	.r2-brand {
		display: flex;
		align-items: center;
		gap: 14px;
	}
	.r2-title {
		font-size: 23px;
		font-weight: 700;
		color: #0f0f10;
		letter-spacing: -0.03em;
	}
	.r2-rows {
		display: flex;
		flex-direction: column;
		gap: 12px;
	}
	.r2-row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		padding: 14px 16px;
		border-radius: 16px;
		background: #faf9fe;
		border: 1px solid #eceaf4;
	}
	.r2-row-left {
		display: flex;
		align-items: center;
		gap: 13px;
	}
	.r2-row-label {
		font-size: 16.5px;
		font-weight: 650;
		color: #16161a;
		letter-spacing: -0.02em;
	}
	.r2-gate {
		margin: -18px auto 0;
		position: relative;
		z-index: 3;
		width: 86%;
		padding: 13px 16px 13px 20px;
		border-radius: 18px;
		background: #ffffff;
		border: 1px solid rgba(102, 99, 216, 0.24);
		box-shadow:
			0 22px 48px rgba(44, 42, 58, 0.13),
			0 4px 12px rgba(102, 99, 216, 0.08);
		display: flex;
		align-items: center;
		justify-content: space-between;
	}
	.r2-gate-label {
		display: flex;
		align-items: center;
		gap: 9px;
		font-size: 14.5px;
		font-weight: 650;
		color: #3f3d4f;
	}
	.r2-review-btn {
		background: linear-gradient(180deg, #7471e5 0%, #6663d8 100%);
		color: #ffffff;
		font-size: 14.5px;
		font-weight: 680;
		letter-spacing: -0.01em;
		padding: 10px 22px;
		border-radius: 12px;
		box-shadow: 0 8px 20px rgba(102, 99, 216, 0.34), inset 0 1px 0 rgba(255, 255, 255, 0.25);
	}

	/* 6. E2EE Sync */
	.sync-wrap {
		position: relative;
		display: flex;
		align-items: center;
		justify-content: center;
		gap: 0;
		width: 940px;
	}
	.sync-card {
		width: 342px;
		padding: 30px 28px;
		position: relative;
		z-index: 2;
	}
	.sync-card-server {
		width: 358px;
		border-color: rgba(102, 99, 216, 0.26);
	}
	.sync-bridge {
		width: 164px;
		position: relative;
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: center;
		z-index: 3;
	}
	.sync-line {
		position: absolute;
		left: -10px;
		right: -10px;
		top: 50%;
		height: 2px;
		background: repeating-linear-gradient(
			to right,
			#9d99ea 0,
			#9d99ea 7px,
			transparent 7px,
			transparent 13px
		);
		transform: translateY(-1px);
	}
	.sync-lock {
		position: relative;
		z-index: 2;
		width: 68px;
		height: 68px;
		border-radius: 999px;
		background: #ffffff;
		border: 2px solid rgba(102, 99, 216, 0.34);
		box-shadow:
			0 0 0 8px rgba(102, 99, 216, 0.08),
			0 16px 34px rgba(44, 42, 58, 0.12);
		display: flex;
		align-items: center;
		justify-content: center;
		color: #6663d8;
	}
	.sync-lock-tag {
		position: absolute;
		top: calc(100% + 14px);
		font-size: 12px;
		font-weight: 720;
		letter-spacing: 0.05em;
		color: #504cc4;
		background: #efedff;
		border: 1px solid rgba(102, 99, 216, 0.24);
		border-radius: 999px;
		padding: 4px 12px;
	}

	/* 7. SQLite disposable cache */
	.sql-wrap {
		display: flex;
		align-items: center;
		justify-content: center;
		gap: 28px;
		width: 870px;
	}
	.sql-left {
		position: relative;
		width: 392px;
		padding: 24px;
		border-radius: 22px;
		background: rgba(255, 255, 255, 0.96);
		border: 1px solid rgba(214, 212, 232, 0.96);
		box-shadow:
			0 26px 60px rgba(44, 42, 58, 0.10),
			0 6px 16px rgba(44, 42, 58, 0.045),
			inset 0 1px 0 #ffffff;
	}
	.sql-mid {
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 8px;
		color: #7c78d4;
		flex-shrink: 0;
	}
	.sql-arrow-badge {
		width: 44px;
		height: 44px;
		border-radius: 999px;
		background: rgba(255, 255, 255, 0.85);
		border: 1.5px dashed #b9b5dc;
		display: flex;
		align-items: center;
		justify-content: center;
	}
	.sql-right {
		width: 352px;
		padding: 28px 26px;
		border-radius: 22px;
		background: rgba(255, 255, 255, 0.62);
		border: 2px dashed rgba(132, 128, 178, 0.8);
		box-shadow: 0 10px 26px rgba(44, 42, 58, 0.04);
	}
	.sql-file-row {
		display: flex;
		align-items: center;
		gap: 13px;
		padding: 13px 14px;
		border-radius: 14px;
		background: #f9f8fd;
		border: 1px solid #eceaf4;
	}

	/* 8. Team pricing */
	.pr-wrap {
		display: flex;
		align-items: center;
		justify-content: center;
		gap: 28px;
		width: 850px;
	}
	.pr-left {
		width: 332px;
		display: flex;
		flex-direction: column;
		gap: 12px;
	}
	.pr-saas-row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		padding: 12px 15px;
		border-radius: 15px;
		background: rgba(255, 255, 255, 0.72);
		border: 1px solid rgba(220, 218, 234, 0.88);
		box-shadow: 0 8px 20px rgba(44, 42, 58, 0.04);
	}
	.pr-saas-left {
		display: flex;
		align-items: center;
		gap: 11px;
		font-size: 15.5px;
		font-weight: 640;
		color: #4f4e5d;
	}
	.pr-noura {
		width: 392px;
		padding: 28px;
		border-color: rgba(102, 99, 216, 0.26);
		box-shadow:
			0 28px 66px rgba(44, 42, 58, 0.11),
			0 6px 18px rgba(102, 99, 216, 0.07),
			inset 0 1px 0 #ffffff;
	}
	.pr-chip-grid {
		display: grid;
		grid-template-columns: 1fr 1fr;
		gap: 10px;
		margin: 20px 0 20px;
	}
	.pr-chip {
		display: flex;
		align-items: center;
		gap: 9px;
		padding: 10px 12px;
		border-radius: 12px;
		background: #f8f7fe;
		border: 1px solid #e9e7f6;
		font-size: 14px;
		font-weight: 640;
		color: #1f1e28;
	}
	.pr-foot {
		padding-top: 16px;
		border-top: 1px solid #efedf6;
		display: flex;
		align-items: center;
		justify-content: space-between;
	}

	/* 9. Wasm plugins */
	.wp-wrap {
		position: relative;
		width: 560px;
	}
	.wp-card {
		padding: 26px 28px;
	}
	.wp-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		margin-bottom: 18px;
	}
	.wp-title {
		font-size: 24px;
		font-weight: 700;
		color: #0f0f10;
		letter-spacing: -0.03em;
	}
	.wp-list {
		display: flex;
		flex-direction: column;
		gap: 10px;
	}
	.wp-row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		padding: 9px 10px;
		border-radius: 14px;
		background: #fbfafe;
		border: 1px solid #efedf7;
	}
	.wp-row-left {
		display: flex;
		align-items: center;
		gap: 14px;
		font-size: 17px;
		font-weight: 650;
		color: #16161a;
		letter-spacing: -0.02em;
	}

	/* 10. Linux packages */
	.lx-wrap {
		width: 610px;
	}
	.lx-card {
		padding: 30px 32px;
	}
	.lx-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		margin-bottom: 24px;
	}
	.lx-brand {
		display: flex;
		align-items: center;
		gap: 16px;
	}
	.lx-noura-tile {
		width: 58px;
		height: 58px;
		border-radius: 16px;
		background: #ffffff;
		border: 1px solid #e6e4f2;
		box-shadow: 0 10px 24px rgba(44, 42, 58, 0.08);
		display: flex;
		align-items: center;
		justify-content: center;
	}
	.lx-grid {
		display: grid;
		grid-template-columns: 1fr 1fr;
		gap: 13px;
		margin-bottom: 22px;
	}
	.lx-pkg {
		display: flex;
		align-items: center;
		gap: 12px;
		padding: 15px 18px;
		border-radius: 15px;
		background: #f9f8fe;
		border: 1px solid #e7e5f4;
		font-size: 18px;
		font-weight: 680;
		color: #0f0f10;
		letter-spacing: -0.02em;
		box-shadow: inset 0 1px 0 #ffffff;
	}
	.lx-pkg-icon {
		width: 34px;
		height: 34px;
		border-radius: 10px;
		display: flex;
		align-items: center;
		justify-content: center;
		flex-shrink: 0;
	}
	.lx-foot {
		padding-top: 18px;
		border-top: 1px solid #efedf6;
		display: flex;
		align-items: center;
		justify-content: space-between;
	}
`;

export function renderScene(scene: SceneId, assets: SceneAssets): string {
	switch (scene) {
		case 'workspace-folder':
			return `
			<div class="scene-stage">
				<div class="ws-wrap">
					<div class="ws-stack">
						<div class="ws-header">
							<span class="ws-folder-pill mono">${ICONS.folder} workspace/</span>
							<span class="pill p-neutral">4 files</span>
						</div>
						<div class="ws-row ws-row-1">
							<span class="fbadge fb-md">MD</span>
							<div>
								<div class="ws-row-name mono">notes.md</div>
								<div class="ws-row-sub">Markdown note</div>
							</div>
						</div>
						<div class="ws-row ws-row-2">
							<span class="fbadge fb-tsk">TSK</span>
							<div>
								<div class="ws-row-name mono">tasks.md</div>
								<div class="ws-row-sub">Action items</div>
							</div>
						</div>
						<div class="ws-row ws-row-3">
							<span class="fbadge fb-cal">CAL</span>
							<div>
								<div class="ws-row-name mono">calendar.md</div>
								<div class="ws-row-sub">Schedule</div>
							</div>
						</div>
						<div class="ws-row ws-row-4">
							<span class="fbadge fb-orb">ORB</span>
							<div>
								<div class="ws-row-name mono">orb.md</div>
								<div class="ws-row-sub">Agent workflow</div>
							</div>
						</div>
					</div>
					<div class="ws-preview">
						<div class="ws-preview-top">
							<div style="display:flex;align-items:center;gap:10px;">
								<span class="fbadge fb-orb" style="min-width:30px;height:30px;border-radius:8px;font-size:10px;">ORB</span>
								<span class="mono" style="font-size:14px;font-weight:700;color:#0f0f10;">orb.md</span>
							</div>
							<span class="pill pill-sq p-indigo">YAML + MD</span>
						</div>
						<div class="ws-code mono">
							<div><span class="m">---</span></div>
							<div><span class="k">id:</span> <span class="s">019a4f8c</span></div>
							<div><span class="k">type:</span> orb</div>
							<div><span class="k">links:</span> [notes, tasks]</div>
							<div><span class="m">---</span></div>
						</div>
						<div class="ws-body-lines">
							<div class="skel-line" style="width:92%;"></div>
							<div class="skel-line" style="width:74%;"></div>
							<div class="skel-line" style="width:58%;background:#e4e1f8;"></div>
						</div>
					</div>
				</div>
			</div>`;

		case 'mcp-bridge':
			return `
			<div class="scene-stage">
				<div class="mcp-wrap">
					<svg class="mcp-wires" viewBox="0 0 920 360" fill="none" aria-hidden="true">
						<path d="M214 102 C272 102 268 180 320 180" stroke="#9e9ae6" stroke-width="2" stroke-dasharray="6 6"/>
						<path d="M214 180 L320 180" stroke="#7d79df" stroke-width="2.2"/>
						<path d="M214 258 C272 258 268 180 320 180" stroke="#9e9ae6" stroke-width="2" stroke-dasharray="6 6"/>
						<path d="M600 180 C642 180 638 136 686 136" stroke="#7d79df" stroke-width="2.2"/>
						<path d="M600 180 C642 180 638 224 686 224" stroke="#9e9ae6" stroke-width="2" stroke-dasharray="6 6"/>
						<circle cx="320" cy="180" r="5" fill="#6663d8"/>
						<circle cx="600" cy="180" r="5" fill="#6663d8"/>
					</svg>
					<div class="mcp-col-left">
						<div class="sc-card-soft mcp-client">
							<span class="sc-tile sc-tile-sm t-amber">${ICONS.spark}</span>
							Claude
						</div>
						<div class="sc-card-soft mcp-client">
							<span class="sc-tile sc-tile-sm t-sky">${ICONS.cursor}</span>
							Cursor
						</div>
						<div class="sc-card-soft mcp-client">
							<span class="sc-tile sc-tile-sm t-slate">${ICONS.cpu}</span>
							Ollama
						</div>
					</div>
					<div class="sc-card mcp-hub">
						<span class="sc-tile sc-tile-lg t-indigo">${ICONS.terminal}</span>
						<div class="mcp-hub-title mono">noura mcp</div>
						<div style="display:flex;gap:8px;align-items:center;">
							<span class="pill p-indigo mono">stdio</span>
							<span class="pill p-emerald"><span class="dot dot-emerald"></span>Local</span>
						</div>
					</div>
					<div class="mcp-col-right">
						<div class="sc-card-soft mcp-file">
							<span class="fbadge fb-md">MD</span>
							<div>
								<div class="ws-row-name mono">notes.md</div>
								<div class="ws-row-sub">Read &amp; search</div>
							</div>
						</div>
						<div class="sc-card-soft mcp-file">
							<span class="fbadge fb-tsk">TSK</span>
							<div>
								<div class="ws-row-name mono">tasks.md</div>
								<div class="ws-row-sub">Typed actions</div>
							</div>
						</div>
					</div>
				</div>
			</div>`;

		case 'meeting-transcription': {
			const bars = [
				16, 28, 42, 24, 54, 68, 38, 60, 46, 72, 34, 52, 64, 30, 44, 22, 48, 32,
				56, 26, 36, 18, 28, 16,
			];
			const waveHtml = bars
				.map((h, i) => {
					const active = i < 15;
					const bg = active
						? i >= 11
							? '#8a86e8'
							: '#6663d8'
						: '#dedcf2';
					return `<span style="height:${h}px;background:${bg};"></span>`;
				})
				.join('');
			return `
			<div class="scene-stage">
				<div class="mtg-wrap">
					<div class="sc-card mtg-audio">
						<div class="mtg-audio-top">
							<div style="display:flex;align-items:center;gap:13px;">
								<span class="sc-tile sc-tile-lg t-rose">${ICONS.mic}</span>
								<div class="mtg-timer">24:18</div>
							</div>
							<span class="pill p-emerald"><span class="dot dot-emerald"></span>Local</span>
						</div>
						<div class="mtg-wave">${waveHtml}</div>
						<div class="mtg-audio-foot">
							<span class="pill p-indigo">Offline STT</span>
							<span class="pill p-neutral">No upload</span>
						</div>
					</div>
					<div class="mtg-doc">
						<div class="mtg-doc-head">
							<div style="display:flex;align-items:center;gap:11px;">
								<span class="fbadge fb-md" style="min-width:32px;height:32px;border-radius:9px;font-size:10px;">MD</span>
								<span class="mono" style="font-size:15.5px;font-weight:700;color:#0f0f10;">meeting.md</span>
							</div>
							<span class="pill pill-sq p-neutral">Transcript</span>
						</div>
						<div class="mtg-turn">
							<span class="mtg-speaker" style="background:#efedff;color:#504cc4;">A</span>
							<div style="flex:1;display:flex;flex-direction:column;gap:8px;padding-top:4px;">
								<div class="skel-line" style="width:94%;background:#dddbf2;"></div>
								<div class="skel-line" style="width:72%;"></div>
							</div>
						</div>
						<div class="mtg-turn">
							<span class="mtg-speaker" style="background:#ecfdf5;color:#047857;">B</span>
							<div style="flex:1;display:flex;flex-direction:column;gap:8px;padding-top:4px;">
								<div class="skel-line" style="width:88%;background:#dddbf2;"></div>
								<div class="skel-line" style="width:56%;"></div>
							</div>
						</div>
					</div>
				</div>
			</div>`;
		}

		case 'rust-rewrite':
			return `
			<div class="scene-stage">
				<div class="rw-wrap">
					<div class="rw-old">
						<div class="rw-head">
							<span class="fbadge fb-ts">TS</span>
							<div>
								<div class="rw-title-old">TypeScript · WebView</div>
								<div class="ws-row-sub">Previous stack</div>
							</div>
						</div>
						<div class="rw-pills">
							<span class="pill p-neutral">Tauri</span>
							<span class="pill p-neutral">DOM</span>
							<span class="pill p-neutral">IPC</span>
						</div>
					</div>
					<div class="rw-arrow">${ICONS.arrowRight}</div>
					<div class="sc-card rw-new">
						<div class="rw-head">
							<span class="fbadge fb-rs" style="min-width:44px;height:44px;border-radius:12px;font-size:13px;">RS</span>
							<div>
								<div class="rw-title-new">Rust · egui</div>
								<div class="ws-row-sub">Desktop core &amp; UI</div>
							</div>
						</div>
						<div class="rw-pills">
							<span class="pill p-indigo">Native</span>
							<span class="pill p-emerald">Single binary</span>
							<span class="pill p-neutral">No WebView</span>
						</div>
					</div>
				</div>
			</div>`;

		case 'rule-of-two':
			return `
			<div class="scene-stage">
				<div class="r2-wrap">
					<div class="sc-card r2-card">
						<div class="r2-head">
							<div class="r2-brand">
								<span class="sc-tile sc-tile-lg t-indigo">${ICONS.shield}</span>
								<div class="r2-title">Rule of Two</div>
							</div>
							<span class="pill p-indigo">Sandbox</span>
						</div>
						<div class="r2-rows">
							<div class="r2-row">
								<div class="r2-row-left">
									<span class="sc-tile t-amber">${ICONS.eye}</span>
									<span class="r2-row-label">Untrusted input</span>
								</div>
								<span class="pill p-amber">Flagged</span>
							</div>
							<div class="r2-row">
								<div class="r2-row-left">
									<span class="sc-tile t-rose">${ICONS.globe}</span>
									<span class="r2-row-label">Outbound tool</span>
								</div>
								<span class="pill p-rose">Gated</span>
							</div>
						</div>
					</div>
					<div class="r2-gate">
						<span class="r2-gate-label">
							<span class="dot dot-indigo"></span>
							Action paused
						</span>
						<span class="r2-review-btn">Review</span>
					</div>
				</div>
			</div>`;

		case 'e2ee-sync':
			return `
			<div class="scene-stage">
				<div class="sync-wrap">
					<div class="sc-card sync-card">
						<div style="display:flex;align-items:center;gap:14px;margin-bottom:18px;">
							<span class="fbadge fb-md" style="min-width:44px;height:44px;border-radius:12px;font-size:12px;">MD</span>
							<div>
								<div class="mono" style="font-size:17px;font-weight:700;color:#0f0f10;">workspace/*.md</div>
								<div class="ws-row-sub">Your device</div>
							</div>
						</div>
						<div style="display:flex;gap:8px;flex-wrap:wrap;">
							<span class="pill p-emerald"><span class="dot dot-emerald"></span>Encrypted locally</span>
						</div>
					</div>
					<div class="sync-bridge">
						<div class="sync-line"></div>
						<div class="sync-lock">${ICONS.lock}</div>
						<span class="sync-lock-tag">E2EE</span>
					</div>
					<div class="sc-card sync-card sync-card-server">
						<div style="display:flex;align-items:center;gap:14px;margin-bottom:18px;">
							<span class="sc-tile sc-tile-lg t-indigo">${ICONS.server}</span>
							<div>
								<div class="mono" style="font-size:18px;font-weight:700;color:#0f0f10;">sync-server</div>
								<div class="ws-row-sub">Ciphertext only</div>
							</div>
						</div>
						<div style="display:flex;gap:8px;flex-wrap:wrap;">
							<span class="pill p-indigo">MIT</span>
							<span class="pill p-neutral">SQLite · Postgres</span>
						</div>
					</div>
				</div>
			</div>`;

		case 'sqlite-cache':
			return `
			<div class="scene-stage">
				<div class="sql-wrap">
					<div class="sql-left">
						<div style="display:flex;align-items:center;justify-content:space-between;margin-bottom:16px;">
							<span class="mono" style="font-size:14px;font-weight:680;color:#545263;">workspace/</span>
							<span class="pill p-emerald"><span class="dot dot-emerald"></span>Canonical</span>
						</div>
						<div style="display:flex;flex-direction:column;gap:11px;">
							<div class="sql-file-row">
								<span class="fbadge fb-md">MD</span>
								<div>
									<div class="ws-row-name mono">notes.md</div>
									<div class="ws-row-sub">Source of truth</div>
								</div>
							</div>
							<div class="sql-file-row">
								<span class="fbadge fb-prj">PRJ</span>
								<div>
									<div class="ws-row-name mono">projects.md</div>
									<div class="ws-row-sub">Source of truth</div>
								</div>
							</div>
						</div>
					</div>
					<div class="sql-mid">
						<div class="sql-arrow-badge">${ICONS.refresh}</div>
					</div>
					<div class="sql-right">
						<div style="display:flex;align-items:center;gap:13px;margin-bottom:16px;">
							<span class="fbadge fb-db" style="min-width:44px;height:44px;border-radius:12px;">DB</span>
							<div>
								<div class="mono" style="font-size:19px;font-weight:700;color:#3d3b4b;">index.sqlite</div>
								<div class="ws-row-sub">Local only</div>
							</div>
						</div>
						<div style="margin-bottom:16px;">
							<span class="pill p-neutral">Rebuildable cache</span>
						</div>
						<div style="display:flex;flex-direction:column;gap:8px;">
							<div class="skel-line" style="width:90%;background:#e4e2f0;"></div>
							<div class="skel-line" style="width:68%;background:#eae8f4;"></div>
						</div>
					</div>
				</div>
			</div>`;

		case 'team-pricing':
			return `
			<div class="scene-stage">
				<div class="pr-wrap">
					<div class="pr-left">
						<div class="pr-saas-row">
							<span class="pr-saas-left"><span class="sc-tile sc-tile-sm t-sky">${ICONS.doc}</span>Notes</span>
							<span class="pill pill-sq p-neutral">×10 seats</span>
						</div>
						<div class="pr-saas-row">
							<span class="pr-saas-left"><span class="sc-tile sc-tile-sm t-emerald">${ICONS.checkSquare}</span>Tasks</span>
							<span class="pill pill-sq p-neutral">×10 seats</span>
						</div>
						<div class="pr-saas-row">
							<span class="pr-saas-left"><span class="sc-tile sc-tile-sm t-amber">${ICONS.spark}</span>AI</span>
							<span class="pill pill-sq p-neutral">×10 seats</span>
						</div>
						<div class="pr-saas-row">
							<span class="pr-saas-left"><span class="sc-tile sc-tile-sm t-rose">${ICONS.waves}</span>Meetings</span>
							<span class="pill pill-sq p-neutral">×10 seats</span>
						</div>
					</div>
					<div class="rw-arrow" style="width:48px;height:48px;">${ICONS.arrowRight}</div>
					<div class="sc-card pr-noura">
						<div style="display:flex;align-items:center;justify-content:space-between;">
							<div style="display:flex;align-items:center;gap:14px;">
								<span class="lx-noura-tile" style="width:52px;height:52px;border-radius:14px;">
									<img src="${assets.nouraDataUrl}" width="38" height="38" alt="" />
								</span>
								<div>
									<div style="font-size:24px;font-weight:720;color:#0f0f10;letter-spacing:-0.03em;">Noura</div>
									<div class="ws-row-sub">10 seats · All-in-one</div>
								</div>
							</div>
						</div>
						<div class="pr-chip-grid">
							<div class="pr-chip"><span class="dot" style="background:#2563eb;"></span>Notes</div>
							<div class="pr-chip"><span class="dot dot-emerald"></span>Tasks</div>
							<div class="pr-chip"><span class="dot" style="background:#f59e0b;"></span>AI</div>
							<div class="pr-chip"><span class="dot dot-rose"></span>Meetings</div>
						</div>
						<div class="pr-foot">
							<span class="pill p-emerald">MIT desktop</span>
							<span class="pill p-indigo">Flat sync</span>
						</div>
					</div>
				</div>
			</div>`;

		case 'wasm-plugins':
			return `
			<div class="scene-stage">
				<div class="wp-wrap">
					<div class="sc-card wp-card">
						<div class="wp-head">
							<div class="wp-title">Plugins</div>
							<span class="pill p-indigo mono">WIT · Sandbox</span>
						</div>
						<div class="wp-list">
							<div class="wp-row">
								<span class="wp-row-left">
									<span class="sc-tile t-emerald">${ICONS.checkSquare}</span>
									Tasks
								</span>
								<span class="pill pill-sq p-neutral mono">Wasm</span>
							</div>
							<div class="wp-row">
								<span class="wp-row-left">
									<span class="sc-tile t-amber">${ICONS.calendar}</span>
									Calendar
								</span>
								<span class="pill pill-sq p-neutral mono">Wasm</span>
							</div>
							<div class="wp-row">
								<span class="wp-row-left">
									<span class="sc-tile t-sky">${ICONS.layers}</span>
									Projects
								</span>
								<span class="pill pill-sq p-neutral mono">Wasm</span>
							</div>
							<div class="wp-row">
								<span class="wp-row-left">
									<span class="sc-tile t-indigo">${ICONS.orbit}</span>
									Orbs
								</span>
								<span class="pill pill-sq p-neutral mono">Wasm</span>
							</div>
							<div class="wp-row">
								<span class="wp-row-left">
									<span class="sc-tile t-rose">${ICONS.waves}</span>
									Transcription
								</span>
								<span class="pill pill-sq p-neutral mono">Wasm</span>
							</div>
						</div>
					</div>
				</div>
			</div>`;

		case 'linux-packages':
			return `
			<div class="scene-stage">
				<div class="lx-wrap">
					<div class="sc-card lx-card">
						<div class="lx-head">
							<div class="lx-brand">
								<span class="lx-noura-tile">
									<img src="${assets.nouraDataUrl}" width="42" height="42" alt="" />
								</span>
								<div>
									<div style="font-size:25px;font-weight:720;color:#0f0f10;letter-spacing:-0.03em;">Noura</div>
									<div style="font-size:14px;color:#666375;font-weight:520;">Linux desktop</div>
								</div>
							</div>
							<span class="pill p-indigo">MIT</span>
						</div>
						<div class="lx-grid">
							<div class="lx-pkg">
								<span class="lx-pkg-icon t-indigo">${ICONS.pkg}</span>
								AppImage
							</div>
							<div class="lx-pkg">
								<span class="lx-pkg-icon t-sky">${ICONS.pkg}</span>
								Flatpak
							</div>
							<div class="lx-pkg">
								<span class="lx-pkg-icon t-rose">${ICONS.pkg}</span>
								<span class="mono">.deb</span>
							</div>
							<div class="lx-pkg">
								<span class="lx-pkg-icon t-amber">${ICONS.pkg}</span>
								<span class="mono">.rpm</span>
							</div>
						</div>
						<div class="lx-foot">
							<span class="pill p-neutral">Wayland · X11 · Rust</span>
							<span class="pill p-emerald"><span class="dot dot-emerald"></span>Native binary</span>
						</div>
					</div>
				</div>
			</div>`;
	}
}
