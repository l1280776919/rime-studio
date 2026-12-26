import { ref } from "vue";
import { ElMessage } from "element-plus";
import { formatInvokeError } from "../utils/error";

export function useErrorHandler() {
  const error = ref<string | null>(null);

  /**
   * Wrap an async operation with standardized error handling.
   * Returns the result on success, or undefined on error.
   * Shows ElMessage.error toast automatically.
   */
  async function withErrorHandling<T>(
    operation: () => Promise<T>,
    options?: { silent?: boolean; toast?: boolean },
  ): Promise<T | undefined> {
    const { silent = false, toast = true } = options ?? {};
    try {
      error.value = null;
      const result = await operation();
      return result;
    } catch (err) {
      const message = formatInvokeError(err);
      error.value = message;
      if (toast && !silent) {
        ElMessage.error(message);
      }
      return undefined;
    }
  }

  return { withErrorHandling, error };
}
