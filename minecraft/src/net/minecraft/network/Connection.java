package net.minecraft.network;

import java.io.BufferedOutputStream;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.net.Socket;
import java.net.SocketAddress;
import java.net.SocketException;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import net.minecraft.network.packet.Packet;
import net.minecraft.network.packet.PacketListener;

public class Connection {
    public static final Object threadCounterLock = new Object();
    public static int readThreads;
    public static int writeThreads;
    private Object writeLock = new Object();
    private Socket socket;
    private final SocketAddress address;
    private DataInputStream dis;
    private DataOutputStream dos;
    private boolean running = true;
    private List<Packet> incoming = Collections.synchronizedList(new ArrayList<>());
    private List<Packet> outgoing = Collections.synchronizedList(new ArrayList<>());
    private List<Packet> outgoing_slow = Collections.synchronizedList(new ArrayList<>());
    private PacketListener packetListener;
    private boolean quitting = false;
    private Thread writeThread;
    private Thread readThread;
    private boolean disconnected = false;
    private String disconnectReason = "";
    private Object[] disconnectReasonObjects;
    private int noInputTicks = 0;
    private int estimatedRemaining = 0;
    public static int[] receivedBytes = new int[256];
    public static int[] sentBytes = new int[256];
    public int fakeLag = 0;
    private int slowWriteDelay = 50;

    public Connection(Socket socket, String name, PacketListener packetListener) throws IOException {
        this.socket = socket;
        this.address = socket.getRemoteSocketAddress();
        this.packetListener = packetListener;

        try {
            socket.setSoTimeout(30000);
            socket.setTrafficClass(24);
        } catch (SocketException e) {
            System.err.println(e.getMessage());
        }

        this.dis = new DataInputStream(socket.getInputStream());
        this.dos = new DataOutputStream(new BufferedOutputStream(socket.getOutputStream(), 5120));
        this.readThread = new Thread(name + " read thread") {
            public void run() {
                synchronized (Connection.threadCounterLock) {
                    Connection.readThreads++;
                }

                try {
                    while (Connection.this.running && !Connection.this.quitting) {
                        while (Connection.this.readTick()) {
                        }

                        try {
                            sleep(100L);
                        } catch (InterruptedException e) {
                        }
                    }
                } finally {
                    synchronized (Connection.threadCounterLock) {
                        Connection.readThreads--;
                    }
                }
            }
        };
        this.writeThread = new Thread(name + " write thread") {
            public void run() {
                synchronized (Connection.threadCounterLock) {
                    Connection.writeThreads++;
                }

                try {
                    while (Connection.this.running) {
                        while (Connection.this.writeTick()) {
                        }

                        try {
                            sleep(100L);
                        } catch (InterruptedException e) {
                        }

                        try {
                            if (Connection.this.dos != null) {
                                Connection.this.dos.flush();
                            }
                        } catch (IOException e) {
                            if (!Connection.this.disconnected) {
                                Connection.this.handleException(e);
                            }

                            e.printStackTrace();
                        }
                    }
                } finally {
                    synchronized (Connection.threadCounterLock) {
                        Connection.writeThreads--;
                    }
                }
            }
        };
        this.readThread.start();
        this.writeThread.start();
    }

    public void send(Packet packet) {
        if (!this.quitting) {
            synchronized (this.writeLock) {
                this.estimatedRemaining = this.estimatedRemaining + packet.getEstimatedSize() + 1;
                if (packet.shouldDelay) {
                    this.outgoing_slow.add(packet);
                } else {
                    this.outgoing.add(packet);
                }
            }
        }
    }

    private boolean writeTick() {
        boolean didSomething = false;

        try {
            if (!this.outgoing.isEmpty() && (this.fakeLag == 0 || System.currentTimeMillis() - this.outgoing.get(0).createTime >= this.fakeLag)) {
                Packet packet;
                synchronized (this.writeLock) {
                    packet = this.outgoing.remove(0);
                    this.estimatedRemaining = this.estimatedRemaining - (packet.getEstimatedSize() + 1);
                }

                Packet.writePacket(packet, this.dos);
                sentBytes[packet.getId()] += packet.getEstimatedSize() + 1;
                didSomething = true;
            }

            if (this.slowWriteDelay-- <= 0
                && !this.outgoing_slow.isEmpty()
                && (this.fakeLag == 0 || System.currentTimeMillis() - this.outgoing_slow.get(0).createTime >= this.fakeLag)) {
                Packet packet;
                synchronized (this.writeLock) {
                    packet = this.outgoing_slow.remove(0);
                    this.estimatedRemaining = this.estimatedRemaining - (packet.getEstimatedSize() + 1);
                }

                Packet.writePacket(packet, this.dos);
                sentBytes[packet.getId()] += packet.getEstimatedSize() + 1;
                this.slowWriteDelay = 0;
                didSomething = true;
            }

            return didSomething;
        } catch (Exception e) {
            if (!this.disconnected) {
                this.handleException(e);
            }

            return false;
        }
    }

    public void wakeThreads() {
        this.readThread.interrupt();
        this.writeThread.interrupt();
    }

    private boolean readTick() {
        boolean didSomething = false;

        try {
            Packet packet = Packet.readPacket(this.dis, this.packetListener.isServer());
            if (packet != null) {
                receivedBytes[packet.getId()] += packet.getEstimatedSize() + 1;
                this.incoming.add(packet);
                didSomething = true;
            } else {
                this.close("disconnect.endOfStream");
            }

            return didSomething;
        } catch (Exception e) {
            if (!this.disconnected) {
                this.handleException(e);
            }

            return false;
        }
    }

    private void handleException(Exception e) {
        e.printStackTrace();
        this.close("disconnect.genericReason", "Internal exception: " + e.toString());
    }

    public void close(String disconnectReason, Object... disconnectReasonObjects) {
        if (this.running) {
            this.disconnected = true;
            this.disconnectReason = disconnectReason;
            this.disconnectReasonObjects = disconnectReasonObjects;
            // The read and write threads end by themselves once running is false and the socket is closed, as it is
            // below: a read or write blocked on the socket then fails. Five seconds on, any still there is woken.
            // (b1.7.3 killed them with Thread.stop, which throws on Java 20 and later.)
            (new Thread() {
                public void run() {
                    try {
                        Thread.sleep(5000L);
                        if (Connection.this.readThread.isAlive()) {
                            Connection.this.readThread.interrupt();
                        }

                        if (Connection.this.writeThread.isAlive()) {
                            Connection.this.writeThread.interrupt();
                        }
                    } catch (InterruptedException e) {
                        e.printStackTrace();
                    }
                }
            }).start();
            this.running = false;

            try {
                this.dis.close();
                this.dis = null;
            } catch (Throwable e) {
            }

            try {
                this.dos.close();
                this.dos = null;
            } catch (Throwable e) {
            }

            try {
                this.socket.close();
                this.socket = null;
            } catch (Throwable e) {
            }
        }
    }

    public void tick() {
        if (this.estimatedRemaining > 1048576) {
            this.close("disconnect.overflow");
        }

        if (this.incoming.isEmpty()) {
            if (this.noInputTicks++ == 1200) {
                this.close("disconnect.timeout");
            }
        } else {
            this.noInputTicks = 0;
        }

        int max = 100;

        while (!this.incoming.isEmpty() && max-- >= 0) {
            Packet packet = this.incoming.remove(0);
            packet.handle(this.packetListener);
        }

        this.wakeThreads();
        if (this.disconnected && this.incoming.isEmpty()) {
            this.packetListener.onDisconnect(this.disconnectReason, this.disconnectReasonObjects);
        }
    }

    public void sendAndQuit() {
        this.wakeThreads();
        this.quitting = true;
        this.readThread.interrupt();
        (new Thread() {
            public void run() {
                try {
                    Thread.sleep(2000L);
                    if (Connection.this.running) {
                        Connection.this.writeThread.interrupt();
                        Connection.this.close("disconnect.closed");
                    }
                } catch (Exception e) {
                    e.printStackTrace();
                }
            }
        }).start();
    }
}
