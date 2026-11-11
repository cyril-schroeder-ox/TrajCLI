export interface TrajCLILiveResidueColor {
	chain: string;
	residue_number: number;
	insertion_code?: string;
	color: string;
}

export interface TrajCLILiveOpenRequest {
	inputPath: string;
	identifier: string;
	cwd: string;
	binary?: string;
	signal?: AbortSignal;
	mode?: "cartoon" | "backbone" | "wireframe";
	color: "structure" | "element" | "chain" | "plddt" | "bfactor" | "rainbow";
	/** Distinguishes an explicit `structure` request from the generic default. */
	explicitColor?: boolean;
	interfaceChain?: string;
	showInteractions: boolean;
	showLigands: boolean;
	residueColors: TrajCLILiveResidueColor[];
}

export type TrajCLILiveOpenHandler = (request: TrajCLILiveOpenRequest) => Promise<void>;

let activeHandler: TrajCLILiveOpenHandler | undefined;

/**
 * Connect the snapshot tool to the interactive extension without coupling
 * either module to the other's lifecycle. Only the active OMP session owns a
 * handler, and replacing it cleanly detaches the previous session.
 */
export function registerTrajCLILiveOpenHandler(handler: TrajCLILiveOpenHandler): () => void {
	activeHandler = handler;
	return () => {
		if (activeHandler === handler) activeHandler = undefined;
	};
}

/**
 * Ask the active interactive OMP session to mount a live viewer.
 *
 * Returns false in print/RPC/headless modes, where no extension handler is
 * attached and the caller should keep the exact FullHD snapshot as fallback.
 */
export async function requestTrajCLILiveOpen(request: TrajCLILiveOpenRequest): Promise<boolean> {
	const handler = activeHandler;
	if (handler === undefined) return false;
	await handler(request);
	return true;
}
