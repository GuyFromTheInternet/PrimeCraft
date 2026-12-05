package net.minecraft.client.harness;

import java.io.BufferedReader;
import java.io.FileDescriptor;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStreamReader;
import java.io.OutputStreamWriter;
import java.io.PrintStream;
import java.io.PrintWriter;
import java.net.ConnectException;
import java.net.InetAddress;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Paths;
import java.util.ArrayList;
import java.util.List;

/**
 * Sends commands to a running harness and prints the replies. It needs nothing but this class on the classpath.
 *
 * <pre>
 *   HarnessClient [--port n] [--wait seconds] command words...   run one command
 *   HarnessClient [--port n] [--wait seconds] --file script.txt   send each line of a file (keeps going after failures)
 *   HarnessClient [--port n] [--wait seconds]                     read commands from standard input
 * </pre>
 *
 * --wait retries the connection for that long, for scripts that start the game and then drive it.
 * Exit code: 0 when every command succeeded, 1 when one failed or errored, 2 when the harness could not be reached.
 */
public class HarnessClient {
    public static void main(String[] args) throws IOException {
        // Replies arrive as UTF-8 and may hold any language's text; print them as UTF-8 too, not in the console's codepage.
        System.setOut(new PrintStream(new FileOutputStream(FileDescriptor.out), true, "UTF-8"));
        System.setErr(new PrintStream(new FileOutputStream(FileDescriptor.err), true, "UTF-8"));
        int port = 25599;
        int waitSeconds = 0;
        String file = null;
        List<String> words = new ArrayList<>();
        for (int i = 0; i < args.length; i++) {
            if (words.isEmpty() && args[i].equals("--port") && i + 1 < args.length) {
                port = Integer.parseInt(args[++i]);
            } else if (words.isEmpty() && args[i].equals("--wait") && i + 1 < args.length) {
                waitSeconds = Integer.parseInt(args[++i]);
            } else if (words.isEmpty() && args[i].equals("--file") && i + 1 < args.length) {
                file = args[++i];
            } else {
                words.add(args[i]);
            }
        }

        Socket socket = connect(port, waitSeconds);
        if (socket == null) {
            System.err.println("No harness is listening on 127.0.0.1:" + port);
            System.exit(2);
        }

        BufferedReader in = new BufferedReader(new InputStreamReader(socket.getInputStream(), StandardCharsets.UTF_8));
        PrintWriter out = new PrintWriter(new OutputStreamWriter(socket.getOutputStream(), StandardCharsets.UTF_8), true);
        boolean ok = true;
        if (!words.isEmpty()) {
            ok = send(join(words), in, out, false);
        } else if (file != null) {
            for (String line : Files.readAllLines(Paths.get(file), StandardCharsets.UTF_8)) {
                line = line.trim();
                if (!line.isEmpty() && !line.startsWith("#")) {
                    ok &= send(line, in, out, true);
                }
            }
        } else {
            BufferedReader stdin = new BufferedReader(new InputStreamReader(System.in, StandardCharsets.UTF_8));
            String line;
            while ((line = stdin.readLine()) != null) {
                line = line.trim();
                if (!line.isEmpty() && !line.startsWith("#")) {
                    ok &= send(line, in, out, true);
                }
            }
        }

        socket.close();
        System.exit(ok ? 0 : 1);
    }

    private static String join(List<String> words) {
        StringBuilder sb = new StringBuilder();
        for (String w : words) {
            if (sb.length() > 0) {
                sb.append(' ');
            }

            // Re-quote words that the shell unquoted, so they stay one argument.
            if (w.isEmpty() || (w.contains(" ") || w.contains("\t")) && !w.startsWith("{") && !w.startsWith("[")) {
                sb.append('"').append(w.replace("\\", "\\\\").replace("\"", "\\\"")).append('"');
            } else {
                sb.append(w);
            }
        }

        return sb.toString();
    }

    private static Socket connect(int port, int waitSeconds) throws IOException {
        long deadline = System.currentTimeMillis() + waitSeconds * 1000L;
        while (true) {
            try {
                Socket socket = new Socket(InetAddress.getLoopbackAddress(), port);
                socket.setTcpNoDelay(true);
                return socket;
            } catch (ConnectException e) {
                if (System.currentTimeMillis() >= deadline) {
                    return null;
                }

                try {
                    Thread.sleep(250L);
                } catch (InterruptedException ie) {
                    return null;
                }
            }
        }
    }

    private static boolean send(String command, BufferedReader in, PrintWriter out, boolean echo) throws IOException {
        if (echo) {
            System.out.println("> " + command);
        }

        out.println(command);
        String line;
        while ((line = in.readLine()) != null) {
            if (line.startsWith("<<< ")) {
                String status = line.substring(4);
                if (status.equals("ok")) {
                    return true;
                }

                System.out.println(status.startsWith("fail") ? "FAIL" + status.substring(4) : "ERROR" + status.substring(5));
                return false;
            }

            System.out.println(line);
        }

        System.out.println("ERROR: the harness closed the connection");
        return false;
    }
}
