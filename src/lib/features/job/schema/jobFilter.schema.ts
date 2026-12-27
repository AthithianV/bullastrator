import { z } from "zod";

export const filterJobSchema = z.object({
  jobId: z.string().trim().optional(),
  jobIdNegate: z.boolean().default(false),
  keyword: z.string().trim().optional(),
  keywordNegate: z.boolean().default(false),
  failedReason: z.string().trim().optional(),
  failedReasonNegate: z.boolean().default(false),
  timestamp: z.string().trim().optional(),
  timestampOp: z.enum(["gte", "lte"]).default("gte"),
  limit: z.number().default(50),
});

// Helper type to use in your Svelte component
export type FilterJobValues = z.infer<typeof filterJobSchema>;
