package dev.mascaron;

import java.util.Arrays;

/** Runs the small programs for movement in a .masc file. See spec/masc-format.md */
final class Programs {
    /** Plain numbers: the inputs, then the constants, then one result after another. */
    static double[] once(Face.Program p, double... inputs) {
        int n = inputs.length + p.constants.length;
        double[] v = Arrays.copyOf(inputs, n + p.once.length / 3);
        System.arraycopy(p.constants, 0, v, inputs.length, p.constants.length);
        for (int i = 0; i < p.once.length; i += 3) v[n++] = calc(p.once[i], v[p.once[i + 1]], v[p.once[i + 2]]);
        return v;
    }

    /** The same for every dot, whole lists at a time. */
    static void each(Face.Move m, double[] v, double[][] slots, int n) {
        int[] o = m.each;
        for (int i = 0; i < o.length; i += 4) {
            double[] d = slots[o[i + 1]];
            if (o[i] == 14) { Arrays.fill(d, 0, n, v[o[i + 2]]); continue; }
            double[] a = slots[o[i + 2]], b = slots[o[i + 3]];
            switch (o[i]) {
                case 0: for (int k = 0; k < n; k++) d[k] = a[k] + b[k]; break;
                case 1: for (int k = 0; k < n; k++) d[k] = a[k] - b[k]; break;
                case 2: for (int k = 0; k < n; k++) d[k] = a[k] * b[k]; break;
                default: int what = o[i]; for (int k = 0; k < n; k++) d[k] = calc(what, a[k], b[k]);
            }
        }
    }

    private static double calc(int what, double a, double b) {
        switch (what) {
            case 0: return a + b;
            case 1: return a - b;
            case 2: return a * b;
            case 3: return a / b;
            case 4: return Math.min(a, b);
            case 5: return Math.max(a, b);
            case 6: return Math.abs(a);
            case 7: return Math.floor(a);
            case 8: return Math.sqrt(a);
            case 9: return Math.sin(a);
            case 10: return Math.cos(a);
            case 11: return Math.exp(a);
            case 12: return Math.pow(Math.max(a, 0), b);
            default: return a < b ? 1 : 0;
        }
    }
}
