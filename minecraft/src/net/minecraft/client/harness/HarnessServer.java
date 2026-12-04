package net.minecraft.client.harness;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStreamReader;
import java.io.OutputStreamWriter;
import java.io.PrintWriter;
import java.net.InetAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;

/**
 * Accepts harness commands on 127.0.0.1 only. The protocol is line based: the client sends one command per line;
 * the harness answers with any number of output lines, then a terminator line "<<< ok", "<<< fail: reason" or
 * "<<< error: reason". Output lines are streamed as the command produces them.
 */
final class HarnessServer extends Thread {
    private final TestHarness harness;
    private final ServerSocket serverSocket;
    private final Set<Connection> connections = ConcurrentHashMap.newKeySet();

    HarnessServer(TestHarness harness, int port) throws IOException {
        super("Harness server");
        this.harness = harness;
        this.serverSocket = new ServerSocket(port, 16, InetAddress.getLoopbackAddress());
        this.setDaemon(true);
    }

    public void run() {
        while (!this.serverSocket.isClosed()) {
            try {
                Socket socket = this.serverSocket.accept();
                Connection connection = new Connection(socket);
                this.connections.add(connection);
                connection.start();
            } catch (IOException e) {
                if (!this.serverSocket.isClosed()) {
                    System.out.println("[harness] accept failed: " + e);
                }
            }
        }
    }

    /** Stops accepting, waits up to timeoutMillis for replies in flight to be sent, then closes everything. */
    void close(long timeoutMillis) {
        try {
            this.serverSocket.close();
        } catch (IOException e) {
        }

        long deadline = System.currentTimeMillis() + timeoutMillis;
        for (Connection c : this.connections) {
            while (c.busy && System.currentTimeMillis() < deadline) {
                try {
                    Thread.sleep(10L);
                } catch (InterruptedException e) {
                    return;
                }
            }

            c.closeQuietly();
        }
    }

    private final class Connection extends Thread {
        private final Socket socket;
        volatile boolean busy;

        Connection(Socket socket) {
            super("Harness connection " + socket.getPort());
            this.socket = socket;
            this.setDaemon(true);
        }

        public void run() {
            try {
                BufferedReader in = new BufferedReader(new InputStreamReader(this.socket.getInputStream(), StandardCharsets.UTF_8));
                final PrintWriter out = new PrintWriter(new OutputStreamWriter(this.socket.getOutputStream(), StandardCharsets.UTF_8));
                String line;
                while ((line = in.readLine()) != null) {
                    line = line.trim();
                    if (line.isEmpty() || line.startsWith("#")) {
                        continue;
                    }

                    this.busy = true;
                    try {
                        Reply reply = HarnessServer.this.harness.submit(line, text -> {
                            synchronized (out) {
                                out.println(text);
                                out.flush();
                            }
                        });
                        synchronized (out) {
                            out.println(reply.terminator());
                            out.flush();
                        }
                    } finally {
                        this.busy = false;
                    }
                }
            } catch (IOException e) {
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
            } finally {
                this.closeQuietly();
                HarnessServer.this.connections.remove(this);
            }
        }

        void closeQuietly() {
            try {
                this.socket.close();
            } catch (IOException e) {
            }
        }
    }
}
